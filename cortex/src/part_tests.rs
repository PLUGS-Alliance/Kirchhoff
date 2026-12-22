//! The parts of ST's G4 family, held to values worked out by hand from ST's manual RM0440. Renode has no clocks, no
//! supply, no flash controller, no amplifier and no trigger wiring of this family, so these tests are all that holds
//! those. Each one names its section.

use crate::amplifier::AmplifierFacts;
use crate::board::{Board, Pin, Source};
use crate::clocks::{ClockFacts, Crystal};
use crate::converter::{ConverterFacts, Input};
use crate::facts::{Facts, PartFacts, PartKind, Region};
use crate::flash::FlashFacts;
use crate::flaws::PartFlaw;
use crate::nvic::{self, Settings};
use crate::pins::PortFacts;
use crate::timer::TimerFacts;
use crate::watchdog::Slow;
use crate::{Cause, Chip};

const CLOCKS: u32 = 0x4000_0000;
const SUPPLY: u32 = 0x4000_1000;
const FLASH: u32 = 0x4000_2000;
const PORT: u32 = 0x4000_3000;
const WIDE: u32 = 0x4000_4000;
const PLAIN: u32 = 0x4000_5000;
const CONVERTERS: u32 = 0x4000_6000;
const AMPLIFIER: u32 = 0x4000_7000;
const DOG: u32 = 0x4000_8000;
const ONCE: u32 = 0x1000;

/// Places of the parts in the made-up chip's file.
const TIMER: usize = 5;
const LIFT: usize = 7;

const A0: Pin = Pin { letter: 0, number: 0 };
const A1: Pin = Pin { letter: 0, number: 1 };
const A2: Pin = Pin { letter: 0, number: 2 };
const A8: Pin = Pin { letter: 0, number: 8 };

/// A made-up chip of this family with round figures, 1 MHz inside, on a board with a crystal of 8 MHz.
fn chip() -> Chip {
    let region = |id: &str, base: u32, fixed: bool| Region { id: String::from(id), bases: vec![base], size: 0x1000, fixed };
    let part = |id: &str, kind: PartKind, base: u32, interrupt: Option<u32>, gate: Option<(u32, u32)>| PartFacts {
        id: String::from(id), kind, base, size: 0x400, interrupt, gate,
    };
    let timer = |channels: u32, wide: bool| {
        PartKind::Timer(TimerFacts { bus: 1, channels, wide, advanced: channels > 0, compare_interrupt: None })
    };
    let mut chip = Chip::on(
        Facts {
            id: String::from("made-up"),
            processor: Settings {
                interrupts: 40, priority_bits: 4, cpuid: 0, mpu_regions: 0, floating_point: false, calibration: 0,
                reference_divider: None,
            },
            hertz: 1_000_000,
            bit_band: false,
            memories: vec![region("flash", 0, true), region("once", ONCE, true), region("sram", 0x2000_0000, false)],
            parts: vec![
                part("clocks", PartKind::Clocks(ClockFacts {
                    inner: 1_000_000, locks: 50e-6, feed: (2_000_000, 8_000_000), swing: (30_000_000, 100_000_000),
                }), CLOCKS, None, None),
                part("supply", PartKind::Supply, SUPPLY, None, Some((0x58, 28))),
                part("flash", PartKind::Flash(FlashFacts {
                    main: 0, once: 1, page: 0x400, steps: [1_000_000, 5_000_000, 6_000_000],
                    most: [2_000_000, 20_000_000, 24_000_000], writes: 80e-6, options: [1, 0x3F, 0x3F, 0],
                }), FLASH, None, None),
                part("port", PartKind::Port(PortFacts { letter: 0, mode: 0xABFF_FFFF, speed: 0, pull: 0x6400_0000 }),
                    PORT, None, Some((0x4C, 0))),
                part("wide", timer(4, true), WIDE, Some(1), Some((0x58, 0))),
                part("plain", timer(0, false), PLAIN, Some(2), Some((0x58, 1))),
                part("converters", PartKind::Converters(ConverterFacts {
                    inputs: vec![vec![(1, Input::Pin(A1)), (2, Input::Pin(A2)), (3, Input::Amplifier(LIFT))]],
                    triggers: vec![(false, 13, TIMER), (true, 14, TIMER)],
                    bits: 12, hold: 5e-12, supply: 20e-6, calibrates: 100, readies: 10, starts: 3, most: 60_000_000,
                }), CONVERTERS, Some(3), Some((0x4C, 13))),
                part("lift", PartKind::Amplifier(AmplifierFacts { inputs: vec![(0, A1)] }), AMPLIFIER, None, None),
                part("dog", PartKind::Independent(Slow { hertz: 1000, window: true }), DOG, None, None),
            ],
            wires: vec![(A8, 6, 4, 0)],
        },
        Board { crystal: Some(Crystal { hertz: 8_000_000, starts: 2e-3 }), reference: 4.096 },
    );
    // A stack, a start, and one handler for everything, which is also the program: instructions of one clock that do
    // nothing, up to the second page, and then back.
    let mut vectors = 0x2000_1000u32.to_le_bytes().to_vec();
    for _ in 1..56 {
        vectors.extend_from_slice(&0x101u32.to_le_bytes());
    }
    assert!(chip.program(0, &vectors));
    let mut idle = Vec::new();
    for _ in 0..383 {
        idle.extend_from_slice(&[0x00, 0xBF]);
    }
    idle.extend_from_slice(&[0x7F, 0xE6]);
    assert!(chip.program(0x100, &idle));
    chip.power_up();
    for (gate, bits) in [(0x4C, 1 | 1 << 13), (0x58, 3 | 1 << 28)] {
        set(&mut chip, CLOCKS + gate, bits);
    }
    chip.run(4);
    chip
}

fn set(chip: &mut Chip, at: u32, value: u32) {
    let _ = chip.keep(at, 4, value, true);
}

fn get(chip: &mut Chip, at: u32) -> u32 {
    chip.bring(at, 4, true).unwrap_or(0xDEAD_BEEF)
}

/// Runs up to a time. The step back at the end of the program can pass it by three clocks.
fn until(chip: &mut Chip, time: u64) {
    while chip.time < time && chip.halt.is_none() {
        chip.step();
    }
}

fn why(chip: &Chip) -> String {
    chip.halt.clone().unwrap_or_default()
}

/// Section 7.2: from the inner oscillator to the crystal times the loop.
fn speed_up(chip: &mut Chip, waits: u32) {
    set(chip, SUPPLY + 0x80, 0);
    set(chip, FLASH, 0x600 | waits);
    set(chip, CLOCKS, 0x100 | 1 << 16);
    assert_eq!(get(chip, CLOCKS) >> 17 & 1, 0);
    let ready = chip.time + 2000;
    until(chip, ready);
    assert_eq!(get(chip, CLOCKS) >> 17 & 1, 1);
    // 8 MHz / 2 x 12 / 2 = 24 MHz.
    set(chip, CLOCKS + 0x0C, 3 | 1 << 4 | 12 << 8 | 1 << 24);
    set(chip, CLOCKS, 0x100 | 1 << 16 | 1 << 24);
    let locked = chip.time + 50;
    until(chip, locked);
    assert_eq!(get(chip, CLOCKS) >> 25 & 1, 1);
    set(chip, CLOCKS + 0x08, 3 | 8 << 4);
}

#[test]
fn the_loop_multiplies_the_crystal() {
    let mut chip = chip();
    speed_up(&mut chip, 3);
    assert_eq!(chip.hertz(), 12_000_000);
    assert_eq!(get(&mut chip, CLOCKS + 0x08) >> 2 & 3, 3);
    let (clock, seconds) = (chip.time, chip.seconds());
    set(&mut chip, CLOCKS + 0x08, 3);
    assert_eq!(chip.hertz(), 24_000_000);
    until(&mut chip, clock + 2400);
    assert!((chip.seconds() - seconds - 100e-6).abs() < 1e-7);
    assert!(chip.halt.is_none());
}

#[test]
fn the_flash_and_the_supply_limit_the_clock() {
    // Section 5.3.3: three waits are enough for 4 x 6 MHz, and two are not.
    let mut chip = chip();
    speed_up(&mut chip, 2);
    assert!(chip.halt.is_none());
    set(&mut chip, CLOCKS + 0x08, 3);
    assert!(why(&chip).contains("2 waits at 24000000 Hz"));
    // Section 6.1.5: the normal voltage only allows 20 MHz here.
    let mut chip = self::chip();
    speed_up(&mut chip, 4);
    set(&mut chip, SUPPLY + 0x80, 0x100);
    assert!(why(&chip).contains("this supply allows 20000000"));
}

#[test]
fn a_loop_that_is_wrongly_set_stops_the_model() {
    // Section 7.4.4: the loop may only be changed while it is off. 8 MHz x 2 is under what it can swing at.
    let mut chip = chip();
    speed_up(&mut chip, 3);
    set(&mut chip, CLOCKS + 0x0C, 3 | 13 << 8);
    assert!(why(&chip).contains("while it runs"));
    let mut chip = self::chip();
    set(&mut chip, CLOCKS + 0x0C, 2 | 12 << 8 | 1 << 24);
    set(&mut chip, CLOCKS, 0x100 | 1 << 24);
    assert!(why(&chip).contains("outside its limits"));
}

#[test]
fn a_crystal_that_stops_calls_the_nmi_until_it_is_cleared() {
    // Section 7.2.10.
    let mut chip = chip();
    speed_up(&mut chip, 3);
    set(&mut chip, CLOCKS, 0x100 | 1 << 16 | 1 << 24 | 1 << 19);
    chip.crack();
    assert_eq!(chip.hertz(), 500_000);
    assert_eq!(get(&mut chip, CLOCKS) >> 16 & 3, 0);
    assert_eq!(get(&mut chip, CLOCKS) >> 24 & 3, 0);
    assert_eq!(get(&mut chip, CLOCKS + 0x1C), 0x100);
    chip.step();
    assert_eq!((chip.running, chip.taken(nvic::NMI)), (nvic::NMI, 1));
    // The handler ends without clearing it, and is called again. Then it clears it.
    assert!(chip.program(0x100, &[0x70, 0x47]));
    chip.step();
    chip.step();
    assert_eq!(chip.taken(nvic::NMI), 2);
    set(&mut chip, CLOCKS + 0x20, 0x100);
    chip.step();
    assert_eq!((chip.running, chip.taken(nvic::NMI)), (0, 2));
    // Without the watch, nobody knows what the chip does.
    let mut chip = self::chip();
    speed_up(&mut chip, 3);
    chip.crack();
    assert!(why(&chip).contains("doesn't have it watched"));
}

#[test]
fn a_part_needs_its_clock_and_two_clocks_more() {
    // Section 7.2.17.
    let mut chip = chip();
    set(&mut chip, CLOCKS + 0x58, 0);
    get(&mut chip, WIDE);
    assert!(why(&chip).contains("whose clock is off"));
    let mut chip = self::chip();
    set(&mut chip, CLOCKS + 0x58, 0);
    set(&mut chip, CLOCKS + 0x58, 1);
    get(&mut chip, WIDE);
    assert!(why(&chip).contains("less than two clocks"));
    let mut chip = self::chip();
    set(&mut chip, WIDE, 1);
    set(&mut chip, CLOCKS + 0x58, 0);
    assert!(why(&chip).contains("switched off while it runs"));
}

#[test]
fn a_reset_shows_its_cause_and_keeps_the_higher_voltage() {
    // Sections 7.4.29 and 6.4.22.
    let mut chip = chip();
    assert_eq!(get(&mut chip, CLOCKS + 0x94) >> 24, 0x0C);
    set(&mut chip, CLOCKS + 0x94, 1 << 23);
    assert_eq!(get(&mut chip, CLOCKS + 0x94) >> 24, 0);
    set(&mut chip, SUPPLY + 0x80, 0);
    set(&mut chip, DOG, 0x5555);
    set(&mut chip, DOG + 8, 1);
    set(&mut chip, DOG, 0xCCCC);
    set(&mut chip, DOG, 0xAAAA);
    // (1 + 1) x 4 clocks of 1 kHz.
    let bites = chip.time + 8000;
    until(&mut chip, bites - 2);
    assert_eq!(chip.starts.len(), 1);
    until(&mut chip, bites + 2);
    assert!(matches!(chip.starts[1].1, Cause::Part(8)));
    assert_eq!(get(&mut chip, CLOCKS + 0x94) >> 24, 0x24);
    set(&mut chip, CLOCKS + 0x58, 1 << 28);
    chip.run(4);
    assert_eq!(get(&mut chip, SUPPLY + 0x80), 0);
}

/// Starts a timer. Gives the time of its first count.
fn count(chip: &mut Chip, timer: u32, divide: u32, end: u32) -> u64 {
    set(chip, timer + 0x28, divide);
    set(chip, timer + 0x2C, end);
    set(chip, timer + 0x14, 1);
    set(chip, timer + 0x10, 0);
    let control = get(chip, timer) | 1;
    set(chip, timer, control);
    chip.time + 1 + divide as u64 + 1
}

#[test]
fn a_timer_counts_its_end_and_one_more() {
    // Sections 29.3.1 and 29.3.2: the period is (3 + 1) x (9 + 1), and the count starts one clock after the switch.
    let mut chip = chip();
    let first = count(&mut chip, PLAIN, 3, 9);
    until(&mut chip, first);
    assert_eq!(get(&mut chip, PLAIN + 0x24), 1);
    until(&mut chip, first + 34);
    assert_eq!((get(&mut chip, PLAIN + 0x24), get(&mut chip, PLAIN + 0x10)), (9, 0));
    until(&mut chip, first + 36);
    assert_eq!((get(&mut chip, PLAIN + 0x24), get(&mut chip, PLAIN + 0x10)), (0, 1));
    set(&mut chip, PLAIN + 0x10, 0);
    until(&mut chip, first + 74);
    assert_eq!(get(&mut chip, PLAIN + 0x10), 0);
    until(&mut chip, first + 76);
    assert_eq!(get(&mut chip, PLAIN + 0x10), 1);
}

#[test]
fn an_update_waits_for_the_repetitions_and_can_be_switched_off() {
    // Sections 28.3.3 and 28.6.1: with 2 repetitions every third overflow is an update.
    let mut chip = chip();
    set(&mut chip, WIDE + 0x30, 2);
    let first = count(&mut chip, WIDE, 0, 99);
    until(&mut chip, first + 250);
    assert_eq!(get(&mut chip, WIDE + 0x10) & 1, 0);
    until(&mut chip, first + 300);
    assert_eq!(get(&mut chip, WIDE + 0x10) & 1, 1);
    set(&mut chip, WIDE, 3);
    set(&mut chip, WIDE + 0x10, 0);
    until(&mut chip, first + 1000);
    assert_eq!(get(&mut chip, WIDE + 0x10) & 1, 0);
    // One pulse: it stops at the update.
    let mut chip = self::chip();
    set(&mut chip, PLAIN, 8);
    let first = count(&mut chip, PLAIN, 0, 99);
    until(&mut chip, first + 500);
    assert_eq!((get(&mut chip, PLAIN), get(&mut chip, PLAIN + 0x24)), (8, 0));
}

#[test]
fn a_pin_is_high_for_as_many_counts_as_the_compare_value() {
    // Sections 28.3.10 and 9.3.2. The pin is lent to the first channel.
    let mut chip = chip();
    set(&mut chip, PORT + 0x24, 6);
    set(&mut chip, PORT, 0xABFE_FFFF);
    set(&mut chip, WIDE + 0x18, 6 << 4 | 1 << 3);
    set(&mut chip, WIDE + 0x34, 30);
    set(&mut chip, WIDE + 0x20, 1);
    let first = count(&mut chip, WIDE, 0, 99);
    assert!(!chip.level(A8));
    set(&mut chip, WIDE + 0x44, 1 << 15);
    assert!(chip.level(A8));
    until(&mut chip, first + 27);
    assert!(chip.level(A8));
    // The new value waits for the end of the period.
    set(&mut chip, WIDE + 0x34, 60);
    until(&mut chip, first + 30);
    assert!(!chip.level(A8));
    until(&mut chip, first + 99 + 57);
    assert!(chip.level(A8));
    until(&mut chip, first + 99 + 60);
    assert!(!chip.level(A8));
    assert_eq!(get(&mut chip, WIDE + 0x10) & 3, 3);
    // Turned round.
    set(&mut chip, WIDE + 0x20, 3);
    assert!(chip.level(A8));
}

#[test]
fn a_compare_value_beyond_the_end_matches_at_the_end() {
    // Section 28.6.6, the flag of a compare.
    let mut chip = chip();
    set(&mut chip, WIDE + 0x34, 200);
    let first = count(&mut chip, WIDE, 0, 99);
    until(&mut chip, first + 90);
    assert_eq!(get(&mut chip, WIDE + 0x10) & 2, 0);
    until(&mut chip, first + 100);
    assert_eq!(get(&mut chip, WIDE + 0x10) & 2, 2);
}

#[test]
fn an_interrupt_comes_with_the_update() {
    let mut chip = chip();
    set(&mut chip, 0xE000_E100, 1 << 2);
    // An update by the program's order would ask for it too.
    let first = count(&mut chip, PLAIN, 1, 499);
    set(&mut chip, PLAIN + 0x0C, 1);
    until(&mut chip, first + 996);
    assert_eq!(chip.taken(18), 0);
    until(&mut chip, first + 1002);
    assert_eq!(chip.taken(18), 1);
}

/// Section 21.4.6 to 21.4.9: the way to switch a converter on. Its clock is the processor's.
fn switch_on(chip: &mut Chip) {
    set(chip, CONVERTERS + 0x308, 1 << 16);
    set(chip, CONVERTERS + 8, 0);
    set(chip, CONVERTERS + 8, 1 << 28);
    chip.run(21);
    set(chip, CONVERTERS + 8, 1 << 28 | 1 << 31);
    assert_eq!(get(chip, CONVERTERS + 8) >> 31, 1);
    chip.run(102);
    assert_eq!(get(chip, CONVERTERS + 8) >> 31, 0);
    chip.run(4);
    set(chip, CONVERTERS + 8, 1 << 28 | 1);
    chip.run(12);
    assert_eq!(get(chip, CONVERTERS), 1);
    assert_eq!(why(chip), "");
}

/// Volts at a pin that a source without resistance holds.
fn volts(chip: &mut Chip, pin: Pin, volts: f64) {
    chip.drive(pin, Source { volts, ohms: 0.0, farads: 0.0 });
}

#[test]
fn a_converter_is_switched_on_step_by_step() {
    let mut chip = chip();
    set(&mut chip, CONVERTERS + 0x308, 1 << 16);
    set(&mut chip, CONVERTERS + 8, 0);
    set(&mut chip, CONVERTERS + 8, 1 << 28);
    chip.run(10);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 << 31);
    assert!(why(&chip).contains("before its own supply was up"));
    // Section 21.4.9: four of its clocks have to pass between the calibration and the switch.
    let mut chip = self::chip();
    set(&mut chip, CONVERTERS + 0x308, 1 << 16);
    set(&mut chip, CONVERTERS + 8, 0);
    set(&mut chip, CONVERTERS + 8, 1 << 28);
    chip.run(21);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 << 31);
    let done = chip.time + 100;
    until(&mut chip, done);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1);
    assert!(why(&chip).contains("less than four of its clocks"));
    let mut chip = self::chip();
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1);
    assert_ne!(why(&chip), "");
}

#[test]
fn a_sequence_gives_a_code_for_each_channel() {
    // Sections 21.4.12 and 21.4.16: 6.5 + 12.5 clocks for each, after the start.
    let mut chip = chip();
    switch_on(&mut chip);
    volts(&mut chip, A1, 1.0);
    volts(&mut chip, A2, 3.0);
    set(&mut chip, CONVERTERS + 0x14, 1 << 3 | 1 << 6);
    set(&mut chip, CONVERTERS + 0x30, 1 | 2 << 6 | 1 << 12);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 | 1 << 2);
    let start = chip.time;
    until(&mut chip, start + 20);
    assert_eq!(get(&mut chip, CONVERTERS) & 0xC, 0);
    until(&mut chip, start + 22);
    assert_eq!(get(&mut chip, CONVERTERS) & 0xC, 4);
    // 1 mV is one step here. Reading the data clears the flag.
    assert_eq!(get(&mut chip, CONVERTERS + 0x40), 3000);
    assert_eq!(get(&mut chip, CONVERTERS) & 0xC, 0);
    until(&mut chip, start + 42);
    assert_eq!(get(&mut chip, CONVERTERS) & 0x1C, 0xC);
    assert_eq!(get(&mut chip, CONVERTERS + 0x40), 1000);
    // A start by the program is over with the sequence.
    assert_eq!(get(&mut chip, CONVERTERS + 8) & 4, 0);
}

#[test]
fn data_that_nobody_reads_are_lost_or_replaced() {
    // Section 21.4.27.
    for (replace, data) in [(0, 3000), (1 << 12, 1000)] {
        let mut chip = chip();
        switch_on(&mut chip);
        volts(&mut chip, A1, 1.0);
        volts(&mut chip, A2, 3.0);
        set(&mut chip, CONVERTERS + 0x0C, 1 << 31 | replace);
        set(&mut chip, CONVERTERS + 0x30, 1 | 2 << 6 | 1 << 12);
        set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 | 1 << 2);
        chip.run(50);
        assert_eq!(get(&mut chip, CONVERTERS) >> 4 & 1, 1);
        assert_eq!(get(&mut chip, CONVERTERS + 0x40), data);
    }
}

#[test]
fn a_timer_starts_the_injected_sequence_which_breaks_in() {
    // Sections 21.4.18 and 21.4.19.
    let mut chip = chip();
    switch_on(&mut chip);
    volts(&mut chip, A1, 1.0);
    volts(&mut chip, A2, 3.0);
    // The regular one: channel 1, 640.5 + 12.5 clocks. The injected one: channel 2 twice, each 2.5 + 12.5.
    set(&mut chip, CONVERTERS + 0x14, 7 << 3);
    set(&mut chip, CONVERTERS + 0x30, 1 << 6);
    set(&mut chip, CONVERTERS + 0x4C, 1 | 14 << 2 | 1 << 7 | 2 << 9 | 2 << 15);
    set(&mut chip, CONVERTERS + 4, 1 << 6);
    set(&mut chip, 0xE000_E100, 1 << 3);
    // The update by the program's order would start it too, so the converter only listens after that.
    let update = count(&mut chip, PLAIN, 0, 199) + 199;
    set(&mut chip, PLAIN + 4, 2 << 4);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 | 1 << 3);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 | 1 << 2);
    until(&mut chip, update + 3 + 28);
    assert_eq!((get(&mut chip, CONVERTERS) & 0x64, chip.taken(19)), (0x20, 0));
    until(&mut chip, update + 3 + 32);
    assert_eq!(chip.taken(19), 1);
    assert_eq!((get(&mut chip, CONVERTERS + 0x80), get(&mut chip, CONVERTERS + 0x84)), (3000, 3000));
    // The trigger stays armed. The regular conversion is made again from its start.
    assert_eq!(get(&mut chip, CONVERTERS + 8) & 0xC, 0xC);
    set(&mut chip, PLAIN, 0);
    until(&mut chip, update + 3 + 30 + 650);
    assert_eq!(get(&mut chip, CONVERTERS) & 4, 0);
    until(&mut chip, update + 3 + 30 + 655);
    assert_eq!(get(&mut chip, CONVERTERS) & 4, 4);
    assert_eq!(get(&mut chip, CONVERTERS + 0x40), 1000);
}

/// Channels 1, 2, 1, 2 in the injected sequence, and other voltages after the second. Then the four results.
fn four_injected(chip: &mut Chip) -> [u32; 4] {
    switch_on(chip);
    volts(chip, A1, 1.0);
    volts(chip, A2, 2.0);
    set(chip, CONVERTERS + 0x0C, 1 << 31);
    set(chip, CONVERTERS + 0x4C, 3 | 1 << 9 | 2 << 15 | 1 << 21 | 2 << 27);
    set(chip, CONVERTERS + 8, 1 << 28 | 1 | 1 << 3);
    let start = chip.time;
    until(chip, start + 3 + 15 + 5);
    volts(chip, A1, 3.0);
    volts(chip, A2, 4.0);
    until(chip, start + 3 + 4 * 15 + 1);
    assert_eq!(get(chip, CONVERTERS) & 0x40, 0x40);
    [0x80, 0x84, 0x88, 0x8C].map(|offset| get(chip, CONVERTERS + offset))
}

#[test]
fn each_injected_result_has_its_own_place() {
    // Sections 21.7.16 and 21.7.18: the place in the sequence is the number of the register. Renode can't check this,
    // because its injected results are always 0, so this test has to see the planted fault.
    assert_eq!(four_injected(&mut chip()), [1000, 2000, 3000, 4000]);
    let mut bent = chip();
    bent.spoil_parts(&[PartFlaw::TurnsRound]);
    assert_eq!(four_injected(&mut bent), [4000, 3000, 2000, 1000]);
}

#[test]
fn many_samples_make_one_value_that_is_rounded() {
    // Section 21.4.30: eight samples, their sum moved right by 3, to the nearest.
    let mut chip = chip();
    switch_on(&mut chip);
    volts(&mut chip, A1, 1.0);
    set(&mut chip, CONVERTERS + 0x30, 1 << 6);
    set(&mut chip, CONVERTERS + 0x10, 1 | 2 << 2 | 3 << 5);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 | 1 << 2);
    let start = chip.time;
    // Three at 1,000 and five at 1,001 are 8,005, and an eighth of it is 1,000.6.
    until(&mut chip, start + 3 + 3 * 15);
    volts(&mut chip, A1, 1.001);
    until(&mut chip, start + 3 + 8 * 15 - 2);
    assert_eq!(get(&mut chip, CONVERTERS) & 4, 0);
    until(&mut chip, start + 3 + 8 * 15 + 1);
    assert_eq!(get(&mut chip, CONVERTERS) & 4, 4);
    assert_eq!(get(&mut chip, CONVERTERS + 0x40), 1001);
}

#[test]
fn a_weak_source_does_not_fill_the_capacitor_in_time() {
    // The capacitor holds 0 V and meets a pin without a capacitance of its own, behind 1 Mohm: the time constant is
    // 5 us, and the sampling of 2.5 clocks takes 2.5 us.
    let mut chip = chip();
    switch_on(&mut chip);
    chip.drive(A1, Source { volts: 4.0, ohms: 1e6, farads: 0.0 });
    set(&mut chip, CONVERTERS + 0x30, 1 << 6);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 | 1 << 2);
    chip.run(30);
    let code = get(&mut chip, CONVERTERS + 0x40) as f64;
    let sampled = 4000.0 * (1.0 - (-2.5f64 / 5.0).exp());
    // The model takes the end of the sampling at a whole clock, up to half a clock early.
    let early = 4000.0 * (1.0 - (-2.0f64 / 5.0).exp());
    assert!(code <= sampled + 1.0 && code >= early - 1.0);
}

#[test]
fn the_amplifier_lifts_a_pin_for_the_converter() {
    // Section 25.3 and the first control register: 2, 4, 8 and so on, up to 64 times.
    let mut chip = chip();
    switch_on(&mut chip);
    volts(&mut chip, A1, 0.05);
    set(&mut chip, AMPLIFIER, 1 | 2 << 5 | 1 << 8 | 4 << 14);
    set(&mut chip, CONVERTERS + 0x30, 3 << 6);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 | 1 << 2);
    chip.run(30);
    assert_eq!(get(&mut chip, CONVERTERS + 0x40), 1600);
    set(&mut chip, AMPLIFIER, 0);
    set(&mut chip, CONVERTERS + 8, 1 << 28 | 1 | 1 << 2);
    chip.run(30);
    assert!(why(&chip).contains("isn't on"));
}

/// Unlocks the flash and asks it to write.
fn unlock(chip: &mut Chip) {
    set(chip, FLASH + 8, 0x4567_0123);
    set(chip, FLASH + 8, 0xCDEF_89AB);
    set(chip, FLASH + 0x14, 1);
}

#[test]
fn the_flash_writes_double_words_once() {
    // Section 5.3.7. The program comes from the flash, so it stands until the flash is done.
    let mut chip = chip();
    unlock(&mut chip);
    set(&mut chip, 0x800, 0x1234_5678);
    assert_eq!(chip.peek(0x800, 4), Some(u32::MAX));
    set(&mut chip, 0x804, 0x9ABC_DEF0);
    assert_eq!((chip.peek(0x800, 4), chip.peek(0x804, 4)), (Some(0x1234_5678), Some(0x9ABC_DEF0)));
    assert!(chip.clocks >= 80);
    assert_eq!(get(&mut chip, FLASH + 0x10), 1 << 16);
    chip.run(100);
    assert_eq!(get(&mut chip, FLASH + 0x10), 0);
    // It isn't blank any more, and only takes zeros.
    set(&mut chip, 0x800, 1);
    set(&mut chip, 0x804, 0);
    assert_eq!(get(&mut chip, FLASH + 0x10), 1 << 3);
    set(&mut chip, FLASH + 0x10, 1 << 3);
    set(&mut chip, 0x800, 0);
    set(&mut chip, 0x804, 0);
    assert_eq!(chip.peek(0x800, 4), Some(0));
    // The area that can be written once works the same.
    chip.run(100);
    set(&mut chip, ONCE, 7);
    set(&mut chip, ONCE + 4, 0);
    assert_eq!(chip.peek(ONCE, 4), Some(7));
    assert_eq!(why(&chip), "");
}

#[test]
fn the_flash_refuses_what_is_wrong() {
    let mut chip = chip();
    // Locked, then a wrong key, which holds until the next reset.
    set(&mut chip, 0x800, 0);
    assert_eq!(get(&mut chip, FLASH + 0x10), 1 << 7);
    assert!(chip.keep(FLASH + 8, 4, 1, true).is_err());
    assert!(chip.keep(FLASH + 8, 4, 0x4567_0123, true).is_err());
    assert_eq!(why(&chip), "");
    let store = |stores: &[(u32, u32)], options: [u32; 4]| {
        let mut chip = self::chip();
        chip.set_options(options);
        unlock(&mut chip);
        for &(at, size) in stores {
            let _ = chip.keep(at, size, 0, true);
        }
        get(&mut chip, FLASH + 0x10)
    };
    let free = [1, 0x3F, 0x3F, 0];
    assert_eq!(store(&[(0x800, 2)], free), 1 << 6);
    assert_eq!(store(&[(0x804, 4)], free), 1 << 5);
    assert_eq!(store(&[(0x800, 4), (0x80C, 4)], free), 1 << 5);
    // Pages 2 and 3 are shut.
    assert_eq!(store(&[(0x800, 4), (0x804, 4)], [1, 3 << 16 | 2, 0x3F, 0]), 1 << 4);
    assert_eq!(store(&[(0x400, 4), (0x404, 4)], [1, 3 << 16 | 2, 0x3F, 0]), 1 << 16);
}

#[test]
fn a_port_drives_reads_and_pulls() {
    // Sections 9.3 and 9.4.
    let mut chip = chip();
    assert_eq!(get(&mut chip, PORT + 0x10), 0xA000);
    // Pins 0 and 1 are outputs, 2 is an input, and the rest stay as they were.
    set(&mut chip, PORT, 0xABFF_FFC5);
    // Setting wins over clearing.
    set(&mut chip, PORT + 0x18, 3 << 16 | 1);
    assert_eq!((get(&mut chip, PORT + 0x14), get(&mut chip, PORT + 0x10) & 7), (1, 1));
    set(&mut chip, PORT + 0x28, 1);
    assert_eq!(get(&mut chip, PORT + 0x14), 0);
    // An open output only pulls down.
    set(&mut chip, PORT + 0x04, 2);
    set(&mut chip, PORT + 0x18, 2);
    assert_eq!(get(&mut chip, PORT + 0x10) & 2, 0);
    set(&mut chip, PORT + 0x0C, 0x6400_0004);
    assert_eq!(get(&mut chip, PORT + 0x10) & 2, 2);
    chip.hold(A2, Some(true));
    assert_eq!(get(&mut chip, PORT + 0x10) & 4, 4);
    chip.hold(A2, None);
    volts(&mut chip, A2, 3.0);
    assert_eq!(get(&mut chip, PORT + 0x10) & 4, 4);
    volts(&mut chip, A2, 1.0);
    assert_eq!(get(&mut chip, PORT + 0x10) & 4, 0);
    volts(&mut chip, A0, 4.0);
    assert_eq!(get(&mut chip, PORT + 0x10) & 1, 0);
}

#[test]
fn a_ports_key_fixes_the_pins_it_names() {
    // Section 9.3.4: three writes and a read, with the same pins each time.
    for (second, fixed) in [(1, true), (2, false)] {
        let mut chip = chip();
        for value in [1 << 16 | 1, second, 1 << 16 | 1] {
            set(&mut chip, PORT + 0x1C, value);
        }
        assert_eq!(get(&mut chip, PORT + 0x1C) >> 16 & 1, fixed as u32);
        set(&mut chip, PORT, 0);
        assert_eq!(get(&mut chip, PORT), if fixed { 3 } else { 0 });
        set(&mut chip, PORT + 0x14, 1);
        assert_eq!(get(&mut chip, PORT + 0x14), 1);
    }
}
