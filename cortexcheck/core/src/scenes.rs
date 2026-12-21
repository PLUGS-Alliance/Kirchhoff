//! Draws scenarios for the interrupt controller, and lays them out for the program `programs/exceptions.s`.

use crate::places::Places;
use crate::random::Random;
use cortex::nvic::{CALL, NMI, SWITCH, TICK};

/// Words of a scenario's row, and how many exceptions play in it.
pub const ROW: u32 = 38;
const PLAYERS: u32 = 8;
/// The most bytes that one scenario may write: each of the eight runs once for its start and once for each job of the
/// others, and so may a hard fault, with three lines of six words each time.
pub const LONGEST: u32 = 26 * 2 * 3 * 24;

/// The jobs that the program knows, by number.
const ASK: u32 = 1;
const CALL_OFF: u32 = 2;
const SET_BASE: u32 = 3;
const MASK: u32 = 4;
const UNMASK: u32 = 5;
const NEW_PRIORITY: u32 = 6;
const TRIGGER: u32 = 7;
const CALL_SYSTEM: u32 = 8;
const MASK_FAULTS: u32 = 9;
const RAISE_BASE: u32 = 10;
const DROP_BASE: u32 = 11;

fn job(random: &mut Random, places: &Places, player: u32, last: bool) -> u32 {
    let place = random.under(PLAYERS);
    let priority = random.next() & 255;
    let kind = match random.under(16) {
        0..=5 => ASK,
        6 => CALL_OFF,
        7 => SET_BASE,
        8 => MASK,
        9 => UNMASK,
        10 => NEW_PRIORITY,
        11 => TRIGGER,
        // A call inside the NMI, or with all faults masked, would lock the processor.
        12 if player != NMI => CALL_SYSTEM,
        // Inside the NMI this does nothing. Renode sets the mask there. The tests of `cortex` hold that case.
        13 if last && player != NMI => MASK_FAULTS,
        14 => RAISE_BASE,
        15 => DROP_BASE,
        _ => ASK,
    };
    let priority = if kind == NEW_PRIORITY { priority } else { priority & places.priorities };
    kind | place << 8 | priority << 16
}

/// The table of scenarios.
pub fn table(random: &mut Random, places: &Places, count: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut word = |value: u32| out.extend_from_slice(&value.to_le_bytes());
    for _ in 0..count {
        word(random.under(8));
        word(if random.often(30) { random.next() & places.priorities } else { 0 });
        word(random.often(20) as u32);
        word(if random.often(50) { 2 } else { 0 });
        word(random.next() & 255 | 1);
        word(random.often(50) as u32);
        let mut players: Vec<u32> = Vec::new();
        while (players.len() as u32) < PLAYERS {
            let number = match random.under(12) {
                0 => NMI,
                1 => CALL,
                2 => SWITCH,
                3 => TICK,
                // Neighbours, and the ends of the range.
                4 => 16,
                5 => 15 + places.interrupts,
                _ => 16 + random.under(places.interrupts),
            };
            if !players.contains(&number) {
                players.push(number);
            }
        }
        // Few levels, so that ties are common.
        let few = random.often(50);
        for &player in players.iter() {
            word(player);
            word(if few { random.under(3) << 6 } else { random.next() & 255 });
            word(job(random, places, player, false));
            word(job(random, places, player, true));
        }
    }
    out
}

/// What each word of a line in the log is.
pub const MAIN: [&str; 3] = ["line", "state", "stack pointer"];
pub const FIELDS: [&str; 6] = ["line", "state", "active", "base priority", "hard fault", "stack pointer"];
