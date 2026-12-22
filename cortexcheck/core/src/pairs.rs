//! Asks the decoder and LLVM the same question of many pairs of halfwords: is this an instruction, and how long?

use crate::one::bits;
use crate::random::Random;
use crate::station::Slip;
use cortex::decode::{decode, is_long, Kind};

/// What comes after a halfword that is an instruction by itself. It changes nothing.
const AFTER: u32 = 0xBF00;

/// Every short instruction, and as many long ones: half drawn from all bits, half from the shapes in `one`.
pub fn questions(random: &mut Random, longs: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for h in 0..0x1_0000 {
        if !is_long(h) {
            out.push((h, AFTER));
        }
    }
    let mut left = longs;
    while left > 0 {
        let pair = if random.often(50) { (random.next() & 0xFFFF | 0xE000, random.next() & 0xFFFF) } else { bits(random) };
        if is_long(pair.0) {
            out.push(pair);
            left -= 1;
        }
    }
    out
}

pub fn bytes(questions: &[(u32, u32)]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(h, l) in questions {
        out.extend_from_slice(&[h as u8, (h >> 8) as u8, l as u8, (l >> 8) as u8]);
    }
    out
}

/// Whether these bits are Arm's own undefined instruction, which has a name and is meant to fault.
pub fn is_udf(h: u32, l: u32) -> bool {
    h & 0xFF00 == 0xDE00 || h & 0xFFF0 == 0xF7F0 && l & 0xF000 == 0xA000
}

#[derive(Default)]
pub struct Answers {
    pub compared: u32,
    /// The bits of the coprocessors, where the floating point is. The model stops there, so its answer is no answer.
    pub coprocessor: u32,
    /// The bits that the decoder calls unpredictable. LLVM knows only some of those, and says 0 for them.
    pub unpredictable: u32,
    /// Differences that the station explains.
    pub known: u32,
    /// Each other pair that differs, with our length and LLVM's.
    pub apart: Vec<(u32, u32, u32, u32)>,
}

pub fn judge(questions: &[(u32, u32)], theirs: &[u8], slips: &[Slip]) -> Answers {
    let mut out = Answers::default();
    for (k, &(h, l)) in questions.iter().enumerate() {
        let op = decode(h, l);
        if op.kind == Kind::Coprocessor {
            out.coprocessor += 1;
            continue;
        }
        if op.kind == Kind::Unpredictable {
            out.unpredictable += 1;
            continue;
        }
        let ours = if op.kind == Kind::Undefined && !is_udf(h, l) { 0 } else { op.size as u32 };
        let other = theirs[k] as u32;
        out.compared += 1;
        if ours == other {
            continue;
        }
        let slip = |slip: &Slip| h & slip.first.0 == slip.first.1 && l & slip.second.0 == slip.second.1;
        if slips.iter().any(slip) {
            out.known += 1;
        } else {
            out.apart.push((h, l, ours, other));
        }
    }
    out
}
