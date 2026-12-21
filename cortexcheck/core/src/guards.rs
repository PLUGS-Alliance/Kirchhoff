//! Draws scenes for the memory protection unit, and lays them out for the program `programs/protection.s`.

use crate::random::Random;

/// Regions that a scene sets. The program keeps the three above them for itself.
const REGIONS: usize = 5;
/// The arena in which the scenes play, from the bottom of the RAM: memory that the program doesn't use.
pub const ARENA: u32 = 0x400;
const ARENA_SIZE: u32 = 0x1000;
/// The most bytes that one scene may write: five lines of a handler, and one of the main program.
pub const LONGEST: u32 = 5 * 24 + 12;
/// The program's own regions let it write its log up to here.
pub const LOG_TOP: u32 = 0x4000;

/// The ways to reach an address, as the program numbers them: loads and stores of 1, 2 and 4 bytes, a jump, a load and
/// a store without privilege, an exception's frame, and a frame that is read back without privilege.
const JUMP: u32 = 6;
const FRAME: u32 = 9;
const WAYS: u32 = 11;

/// The settings that Arm's manual defines. 4 is not one of them.
const RIGHTS: [u32; 7] = [0, 1, 2, 3, 5, 6, 7];

/// The table of scenes. `ram` is the RAM's address.
pub fn table(random: &mut Random, ram: u32, count: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut word = |value: u32| out.extend_from_slice(&value.to_le_bytes());
    for _ in 0..count {
        // On, with or without the map behind it, and with or without a say during faults. Now and then off.
        word(if random.often(5) { 0 } else { 1 | random.under(4) << 1 });
        let mut edges = Vec::new();
        for _ in 0..REGIONS {
            let power = 4 + random.under(9);
            let size = 2u32 << power;
            // Within 8 KB from the bottom of the RAM, which holds the arena.
            let base = ram + (random.under(0x2000) & !(size - 1));
            let parts = if power >= 7 && random.often(50) { random.next() & 0xFF } else { 0 };
            let rights = RIGHTS[random.under(RIGHTS.len() as u32) as usize];
            // Ordinary memory, so that an access may stand at any byte.
            let shape = random.often(40) as u32 * (1 << 28) | rights << 24 | 0xB << 16 | parts << 8 | power << 1;
            word(base);
            word(shape | random.often(85) as u32);
            edges.push(base);
            edges.push(base + size);
            if power >= 7 {
                edges.push(base + (random.under(8) << (power - 2)));
            }
        }
        let way = random.under(WAYS);
        let mut at = if random.often(65) {
            edges[random.under(edges.len() as u32) as usize].wrapping_add(random.under(9)).wrapping_sub(5)
        } else {
            ram + random.under(0x2000)
        };
        if way >= FRAME {
            // The stack pointer that the frame hangs from.
            at = at.wrapping_add(random.under(10) * 4) & !7;
        } else if way == JUMP {
            at &= !1;
        }
        let low = ram + ARENA + if way >= FRAME { 40 } else { 0 };
        at = at.clamp(low, ram + ARENA + ARENA_SIZE - 8);
        word(at);
        word(way);
        let plain = random.often(50) as u32;
        word(if way >= FRAME { 2 | plain } else { plain });
    }
    out
}

/// What each word of a handler's line in the log is.
pub const FIELDS: [&str; 6] = ["handler", "faults", "fault address", "hard fault", "program's place", "way back"];
/// And of the main program's.
pub const MAIN: [&str; 3] = ["scene", "value", "memory"];
