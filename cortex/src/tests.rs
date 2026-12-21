//! What Renode can't answer, held to values worked out by hand from Arm's manual for the M profile. The station
//! `stations/cortex-renode.json` names each place where Renode leaves the manual; each has its test here.

use crate::facts::{Facts, PartFacts, PartKind, Region};
use crate::nvic::{self, Settings};
use crate::watchdog::Slow;
use crate::Chip;

const CODE: u32 = 0x200;
const RAM: u32 = 0x2000_0000;
const TOP: u32 = RAM + 0x1000;
const HANDLER: u32 = 0x180;

/// A made-up chip, so that no test leans on a real one's figures.
fn chip(priority_bits: u32) -> Chip {
    let region = |id: &str, base: u32, size: u32, fixed: bool| Region { id: String::from(id), bases: vec![base], size, fixed };
    let mut chip = Chip::new(Facts {
        id: String::from("made-up"),
        processor: Settings {
            interrupts: 40, priority_bits, cpuid: 0, mpu_regions: 0, floating_point: false, calibration: 0,
            reference_divider: None,
        },
        hertz: 1_000_000,
        bit_band: false,
        memories: vec![region("flash", 0, 0x1000, true), region("sram", RAM, 0x1000, false)],
        parts: vec![PartFacts {
            id: String::from("dog"),
            kind: PartKind::Independent(Slow { hertz: 1000, window: true }),
            base: 0x4000_3000,
            size: 0x400,
            interrupt: None,
            gate: None,
        }],
        wires: Vec::new(),
    });
    // The first stack pointer, the start, and one handler for everything: `b .`.
    let mut vectors = Vec::new();
    vectors.extend_from_slice(&TOP.to_le_bytes());
    vectors.extend_from_slice(&(CODE + 1).to_le_bytes());
    for _ in 2..56 {
        vectors.extend_from_slice(&(HANDLER + 1).to_le_bytes());
    }
    assert!(chip.program(0, &vectors));
    assert!(chip.program(HANDLER, &[0xFE, 0xE7]));
    chip.power_up();
    chip
}

/// Puts halfwords where the program stands, and runs so many instructions of it.
fn run(chip: &mut Chip, halves: &[u16], steps: u32) {
    let mut bytes = Vec::new();
    for half in halves {
        bytes.extend_from_slice(&half.to_le_bytes());
    }
    assert!(chip.program(chip.at, &bytes));
    for _ in 0..steps {
        chip.step();
    }
    assert!(chip.halt.is_none());
}

/// A word of the frame that the last exception stored.
fn frame(chip: &Chip, k: u32) -> u32 {
    let stack = if chip.r[14] & 4 != 0 { chip.other } else { chip.r[13] };
    chip.peek(stack + 4 * k, 4).unwrap()
}

#[test]
fn a_jump_to_an_even_address_faults_at_the_target() {
    for jump in [0x4700u16, 0x4780] {
        // bx r0, blx r0
        let mut chip = chip(4);
        chip.r[0] = 0x300;
        run(&mut chip, &[jump], 1);
        chip.step();
        assert_eq!(chip.nvic.fault, nvic::BAD_STATE);
        assert_eq!(frame(&chip, 6), 0x300);
        assert_eq!(frame(&chip, 7) >> 24 & 1, 0);
        assert_eq!(chip.running, nvic::HARD);
    }
}

#[test]
fn what_arm_leaves_undefined_faults_where_it_stands() {
    // A long product with its last field set, a pair of the A profile, its two returns, and Arm's own.
    for pair in [[0xFB8B, 0xBF79], [0xE8DA, 0xFF6F], [0xE80D, 0xC000], [0xE990, 0xC000], [0xDE00, 0xBF00]] {
        let mut chip = chip(4);
        run(&mut chip, &pair, 1);
        assert_eq!(chip.nvic.fault, nvic::UNDEFINED);
        assert_eq!(frame(&chip, 6), CODE);
    }
}

#[test]
fn some_loads_must_stand_on_a_words_edge() {
    let load = |halves: &[u16], trap: bool| {
        let mut chip = chip(4);
        chip.r[0] = RAM + 0x101;
        if trap {
            chip.nvic.configuration |= nvic::TRAP_UNALIGNED;
        }
        run(&mut chip, halves, 1);
        chip.nvic.fault
    };
    // ldrd, ldm and ldrex always. ldr and ldrh only when asked to. ldrb never.
    for halves in [[0xE9D0u16, 0x1200], [0xE890, 0x0006], [0xE850, 0x1F00]] {
        assert_eq!(load(&halves, false), nvic::UNALIGNED);
    }
    for halves in [[0x6801u16, 0xBF00], [0x8801, 0xBF00]] {
        assert_eq!(load(&halves, false), 0);
        assert_eq!(load(&halves, true), nvic::UNALIGNED);
    }
    assert_eq!(load(&[0x7801, 0xBF00], true), 0);
}

#[test]
fn a_write_to_the_flags_changes_what_its_mask_names() {
    // msr apsr_g, r0; msr apsr_nzcvq, r0; msr apsr_nzcvqg, r0
    for (mask, flags) in [(0x8400u16, 0x000A_0000), (0x8800, 0xF800_0000), (0x8C00, 0xF80A_0000)] {
        let mut chip = chip(4);
        chip.r[0] = 0xFFFA_FFFF;
        run(&mut chip, &[0xF380, mask], 1);
        assert_eq!(chip.flags(), flags);
        assert_eq!(chip.block, 0);
    }
    // The interrupt and execution status can't be written, with privilege or without.
    let mut chip = chip(4);
    chip.r[0] = u32::MAX;
    run(&mut chip, &[0xF380, 0x8806], 1);
    assert_eq!((chip.flags(), chip.block), (0, 0));
    // The flags can, without privilege as well.
    let mut chip = self::chip(4);
    chip.unprivileged = true;
    chip.r[0] = 0x9000_0000;
    run(&mut chip, &[0xF380, 0x8802], 1);
    assert_eq!(chip.flags(), 0x9000_0000);
}

#[test]
fn a_read_of_the_status_shows_the_flags_and_no_execution_bits() {
    let mut chip = chip(4);
    chip.n = true;
    chip.lanes = 0b0101;
    // mrs r1, xpsr
    run(&mut chip, &[0xF3EF, 0x8103], 1);
    assert_eq!(chip.r[1], 0x8005_0000);
}

#[test]
fn a_stack_pointer_reads_as_nothing_without_privilege() {
    let mut chip = chip(4);
    chip.unprivileged = true;
    chip.r[1] = 7;
    // mrs r1, msp
    run(&mut chip, &[0xF3EF, 0x8108], 1);
    assert_eq!(chip.r[1], 0);
}

#[test]
fn an_exception_saves_the_four_flags_and_goes_to_the_main_stack() {
    let mut chip = chip(4);
    // The program's own stack: msr psp, r0; then control, r1.
    chip.r[0] = RAM + 0x800;
    chip.r[1] = 2;
    run(&mut chip, &[0xF380, 0x8809, 0xF381, 0x8814], 2);
    assert_eq!(chip.r[13], RAM + 0x800);
    chip.lanes = 0b1001;
    run(&mut chip, &[0xDF00], 1);
    assert_eq!(frame(&chip, 7) >> 16 & 15, 0b1001);
    assert_eq!((chip.running, chip.r[14], chip.r[13]), (nvic::CALL, 0xFFFF_FFFD, TOP));
    // Inside the handler the choice of stack reads 0: mrs r1, control.
    chip.at = 0x400;
    run(&mut chip, &[0xF3EF, 0x8114], 1);
    assert_eq!(chip.r[1], 0);
    // And back, with other flags in between: bx lr.
    chip.lanes = 0;
    run(&mut chip, &[0x4770], 1);
    assert_eq!((chip.running, chip.lanes, chip.r[13]), (0, 0b1001, RAM + 0x800));
}

#[test]
fn faults_can_not_be_masked_from_inside_the_nmi_or_a_hard_fault() {
    for (number, masked) in [(nvic::NMI, false), (nvic::HARD, false), (nvic::CALL, true)] {
        let mut chip = chip(4);
        chip.enter(number, CODE);
        chip.at = 0x400;
        // cpsid f
        run(&mut chip, &[0xB671], 1);
        assert_eq!(chip.nvic.faultmask, masked);
        // And a return clears it: bx lr.
        run(&mut chip, &[0x4770], 1);
        assert!(!chip.nvic.faultmask);
    }
}

#[test]
fn a_store_of_many_moves_its_base_even_if_it_stores_it() {
    let mut chip = chip(4);
    chip.r[0] = RAM + 0x100;
    // stmia r0!, {r0, r5, r6}
    run(&mut chip, &[0xC061], 1);
    assert_eq!(chip.r[0], RAM + 0x10C);
    assert_eq!(chip.peek(RAM + 0x100, 4), Some(RAM + 0x100));
}

#[test]
fn a_halfword_into_the_program_counter_does_nothing_or_is_unpredictable() {
    // DDI 0403E.e, tables A5-19 and A5-20: the first halfword, the second, and whether it does nothing.
    let cases: [([u16; 2], bool); 9] = [
        ([0xF8B0, 0xF004], true), ([0xF830, 0xFC04], true), ([0xF830, 0xF001], true), ([0xF830, 0xFB04], false),
        ([0xF830, 0xFE04], false), ([0xF8BF, 0xF004], false), ([0xF9BF, 0xF004], true), ([0xF89F, 0xF004], true),
        ([0xF99F, 0xF004], true),
    ];
    for (halves, nothing) in cases {
        let mut chip = chip(4);
        assert!(chip.program(CODE, &[halves[0] as u8, (halves[0] >> 8) as u8, halves[1] as u8, (halves[1] >> 8) as u8]));
        chip.r[0] = RAM;
        chip.step();
        assert_eq!(chip.halt.is_none(), nothing);
    }
}

#[test]
fn sums_side_by_side() {
    // Each by hand: r0 and r1, the instruction into r2, the answer, and the four flags where it sets them.
    let cases: [(u32, u32, [u16; 2], u32, Option<u8>); 7] = [
        // uhadd8: 0xFE + 0x20 = 0x11E, and half of it 0x8F; 0xFF + 0 = 0xFF, and half of it 0x7F.
        (0xFFFF_FFFE, 0x0000_0020, [0xFA80, 0xF261], 0x7F7F_7F8F, None),
        // uhsub8: 0 - 1 = -1, and half of it, rounded down, -1; 0x10 - 0 = 0x10, and half of it 8.
        (0x1000_0010, 0x0001_0100, [0xFAC0, 0xF261], 0x08FF_FF08, None),
        // usub16: 0x10 - 0x9930 and 0 - 0x6551 are both below zero.
        (0x0000_0010, 0x6551_9930, [0xFAD0, 0xF241], 0x9AAF_66E0, Some(0)),
        // uasx: 0xEF - 0 is not below zero; 0x2A + 2 carries nothing.
        (0x002A_00EF, 0x0000_0002, [0xFAA0, 0xF241], 0x002C_00EF, Some(0b0011)),
        // usax: 0 + 0x8000 carries nothing; 0x800 - 0 is not below zero.
        (0x0800_0000, 0x8000_0000, [0xFAE0, 0xF241], 0x0800_8000, Some(0b1100)),
        // ssax: 0x787 + 0 is not below zero; 0xD200, which is -0x2E00, less 0x1F is.
        (0xD200_0787, 0x0000_001F, [0xFAE0, 0xF201], 0xD1E1_0787, Some(0b0011)),
        // sasx: 1 - 2 is below zero; 3 + 4 is not.
        (0x0003_0001, 0x0002_0004, [0xFAA0, 0xF201], 0x0007_FFFF, Some(0b1100)),
    ];
    for (n, m, halves, answer, flags) in cases {
        let mut chip = chip(4);
        chip.r[0] = n;
        chip.r[1] = m;
        chip.lanes = 0b0110;
        run(&mut chip, &halves, 1);
        assert_eq!(chip.r[2], answer);
        assert_eq!(chip.lanes, flags.unwrap_or(0b0110));
    }
}

#[test]
fn a_coprocessor_that_is_not_there_has_its_own_fault() {
    // cdp2 and mcr2
    for pair in [[0xFE43u16, 0x305A], [0xFE00, 0x1110]] {
        let mut chip = chip(4);
        run(&mut chip, &pair, 1);
        assert_eq!(chip.nvic.fault, nvic::NO_COPROCESSOR);
    }
}

#[test]
fn a_base_priority_keeps_only_the_bits_that_the_chip_has() {
    for (bits, kept) in [(2, 0x40), (3, 0x40), (4, 0x50), (8, 0x57)] {
        let mut chip = chip(bits);
        chip.r[0] = 0x57;
        // msr basepri, r0; mrs r1, basepri
        run(&mut chip, &[0xF380, 0x8811, 0xF3EF, 0x8111], 2);
        assert_eq!(chip.r[1], kept);
    }
}

#[test]
fn the_state_register_names_the_most_urgent_that_waits() {
    let mut chip = chip(4);
    // Interrupts 3 and 5 are enabled, 5 is the more urgent, and both are masked.
    chip.nvic.primask = true;
    chip.nvic.write(0x100, 1 << 3 | 1 << 5, u32::MAX);
    chip.nvic.write(0x400, 0x8000_0000, u32::MAX);
    chip.nvic.write(0x404, 0x0000_4000, u32::MAX);
    chip.nvic.write(0x200, 1 << 3 | 1 << 5 | 1 << 7, u32::MAX);
    let state = chip.nvic.read(0xD04, 0).unwrap();
    assert_eq!(state >> 12 & 0x1FF, 16 + 5);
    // An interrupt waits, which is bit 22. No exception runs, so no other one is under it.
    assert_eq!(state >> 22 & 1, 1);
    assert_eq!(state & 511, 0);
}

#[test]
fn an_address_where_nothing_answers_is_a_bus_fault() {
    let mut chip = chip(4);
    chip.r[0] = 0x1000_0000;
    // ldr r1, [r0]
    run(&mut chip, &[0x6801], 1);
    assert_eq!(chip.nvic.fault, nvic::DATA_FAILED | nvic::BUS_ADDRESS_VALID);
    assert_eq!(chip.nvic.bus_address, 0x1000_0000);
    assert_eq!(chip.nvic.hard_fault, nvic::FORCED);
}

/// A chip whose protection unit has these regions, base and shape, and is on with this control word.
fn guarded(regions: &[(u32, u32)], control: u32) -> Chip {
    let mut chip = chip(4);
    chip.facts.processor.mpu_regions = 8;
    chip.nvic = nvic::Nvic::new(chip.facts.processor.clone());
    for (k, &(base, shape)) in regions.iter().enumerate() {
        assert!(chip.nvic.write(0xD9C, base | 16 | k as u32, u32::MAX) == nvic::Asked::Nothing);
        assert!(chip.nvic.write(0xDA0, shape, u32::MAX) == nvic::Asked::Nothing);
    }
    // The handlers of the three faults may run.
    assert!(chip.nvic.write(0xD24, 7 << 16, u32::MAX) == nvic::Asked::Nothing);
    assert!(chip.nvic.write(0xD94, control, u32::MAX) == nvic::Asked::Nothing);
    chip
}

/// A region of ordinary memory: its rights, and its size as a power of 2 less one.
fn shape(rights: u32, power: u32) -> u32 {
    rights << 24 | 0xB << 16 | power << 1 | 1
}

const LOAD: [u16; 2] = [0x6801, 0xBF00];
const STORE: [u16; 2] = [0x6001, 0xBF00];

#[test]
fn a_refused_access_names_its_address() {
    // The whole RAM may be read, and 256 bytes of it, less their second eighth, not at all.
    for (at, fault) in [(0x100, true), (0x11C, true), (0x120, false), (0x13C, false), (0x140, true), (0x200, false)] {
        let mut chip = guarded(&[(RAM, shape(3, 11)), (RAM + 0x100, shape(0, 7) | 2 << 8)], 5);
        chip.r[0] = RAM + at;
        run(&mut chip, &LOAD, 1);
        let expected = if fault { nvic::DATA_REFUSED | nvic::MEMORY_ADDRESS_VALID } else { 0 };
        assert_eq!(chip.nvic.fault, expected);
        if fault {
            assert_eq!(chip.nvic.memory_address, RAM + at);
            assert_eq!(chip.running, nvic::MEMORY);
        }
    }
}

#[test]
fn an_access_over_an_edge_is_refused_at_the_edge() {
    // The first two bytes may be stored, and the next two may not.
    let mut chip = guarded(&[(RAM, shape(3, 11)), (RAM + 0x100, shape(5, 7))], 5);
    chip.r[0] = RAM + 0xFE;
    chip.r[1] = 0x4433_2211;
    run(&mut chip, &STORE, 1);
    assert_eq!(chip.nvic.memory_address, RAM + 0x100);
    assert_eq!(chip.peek(RAM + 0xFC, 4), Some(0x2211_0000));
    assert_eq!(chip.peek(RAM + 0x100, 4), Some(0));
}

#[test]
fn the_unit_looks_away_during_a_hard_fault_unless_it_is_told_not_to() {
    for (control, fault) in [(1, false), (3, true)] {
        let mut chip = guarded(&[(0, shape(6, 11)), (RAM + 0x800, shape(3, 10)), (RAM, shape(0, 7))], control);
        chip.r[0] = RAM;
        chip.nvic.faultmask = true;
        chip.nvic.refresh();
        run(&mut chip, &LOAD, 1);
        assert_eq!(chip.nvic.fault != 0, fault);
        // With all faults masked, a refused load locks the processor.
        assert_eq!(chip.locked(), fault);
    }
}

#[test]
fn an_exceptions_frame_that_is_refused_names_no_address() {
    let mut chip = guarded(&[(RAM + 0x100, shape(6, 7))], 5);
    chip.r[13] = RAM + 0x120;
    // svc #0. Its handler and the fault's have the same priority, and the lower number goes first.
    run(&mut chip, &[0xDF00], 1);
    assert_eq!(chip.nvic.fault, nvic::STACK_REFUSED);
    assert_eq!(chip.running, nvic::MEMORY);
    assert_eq!(chip.r[13], RAM + 0x100);
}

#[test]
fn a_frame_is_stored_and_read_back_with_the_programs_own_rights() {
    // Only privileged code may touch this stack.
    let stack = [(RAM + 0x100, shape(1, 7))];
    for (unprivileged, fault) in [(false, 0), (true, nvic::STACK_REFUSED)] {
        let mut chip = guarded(&stack, 5);
        // The program itself may run from where it is without privilege.
        chip.nvic.write(0xD9C, 16 | 1, u32::MAX);
        chip.nvic.write(0xDA0, shape(6, 11), u32::MAX);
        chip.unprivileged = unprivileged;
        chip.on_process = true;
        chip.other = TOP;
        chip.r[13] = RAM + 0x180;
        run(&mut chip, &[0xDF00], 1);
        assert_eq!(chip.nvic.fault, fault);
        if fault == 0 {
            // The handler takes the program's privilege away, and its frame can't be read back.
            chip.unprivileged = true;
            assert!(chip.program(HANDLER, &[0x70, 0x47]));
            chip.step();
            assert_eq!(chip.nvic.fault, nvic::UNSTACK_REFUSED);
            assert_eq!(chip.running, nvic::MEMORY);
        }
    }
}

#[test]
fn a_long_instruction_is_refused_for_its_second_half() {
    // movs r0, #1, then a long instruction whose second half stands where nothing may run.
    let mut chip = guarded(&[(CODE + 0x20, shape(3, 4) | 1 << 28)], 5);
    let at = CODE + 0x1C;
    assert!(chip.program(at, &[0x01, 0x20, 0x4F, 0xF0, 0x02, 0x00]));
    chip.at = at;
    chip.step();
    assert_eq!((chip.r[0], chip.nvic.fault), (1, 0));
    chip.step();
    assert_eq!(chip.nvic.fault, nvic::FETCH_REFUSED);
    assert_eq!(frame(&chip, 6), CODE + 0x1E);
    assert_eq!(chip.r[0], 1);
}

#[test]
fn a_vector_and_the_processors_own_registers_are_never_refused() {
    // Nothing may be read in the first 256 bytes, where the vectors are, nor among the processor's registers.
    let mut chip = guarded(&[(0, shape(0, 7)), (0xE000_0000, shape(0, 19))], 5);
    chip.r[0] = 0xE000_ED94;
    run(&mut chip, &[0x6801, 0xDF00], 2);
    assert_eq!((chip.r[1], chip.nvic.fault), (5, 0));
    assert_eq!(chip.running, nvic::CALL);
    assert_eq!(chip.at, HANDLER);
}

#[test]
fn a_setting_of_the_unit_that_arm_leaves_open_stops_the_model() {
    let open = [
        // Under 32 bytes, off its own multiple, too small to have parts, and the rights 4.
        (RAM, shape(3, 3)), (RAM + 0x80, shape(3, 7)), (RAM, shape(3, 6) | 1 << 8), (RAM, shape(4, 7)),
    ];
    for (base, shape) in open {
        let mut chip = guarded(&[(base, shape)], 0);
        assert!(chip.nvic.write(0xD94, 1, u32::MAX) != nvic::Asked::Nothing);
    }
    // To look during faults while it is off, a region that the chip doesn't have, and half a register.
    let mut chip = guarded(&[], 0);
    assert!(chip.nvic.write(0xD94, 2, u32::MAX) != nvic::Asked::Nothing);
    assert!(chip.nvic.write(0xD98, 8, u32::MAX) != nvic::Asked::Nothing);
    assert!(chip.nvic.write(0xD98, 1, 0xFFFF) != nvic::Asked::Nothing);
    // An access that isn't aligned, where the program says that a device is.
    let mut chip = guarded(&[(RAM, 3 << 24 | 7 << 1 | 1)], 5);
    chip.r[0] = RAM + 1;
    assert!(chip.program(CODE, &[0x01, 0x68]));
    chip.step();
    assert!(chip.halt.is_some());
}

#[test]
fn a_region_can_be_set_through_the_other_names_of_its_registers() {
    let mut chip = guarded(&[], 0);
    for (k, offset) in [0xD9C, 0xDA4, 0xDAC, 0xDB4].iter().enumerate() {
        let k = k as u32;
        assert!(chip.nvic.write(*offset, RAM + 0x20 * k | 16 | k, u32::MAX) == nvic::Asked::Nothing);
        assert!(chip.nvic.write(offset + 4, shape(3, 4), u32::MAX) == nvic::Asked::Nothing);
    }
    assert_eq!(chip.nvic.read(0xD90, 0), Some(8 << 8));
    assert_eq!(chip.nvic.read(0xD98, 0), Some(3));
    assert!(chip.nvic.write(0xD98, 2, u32::MAX) == nvic::Asked::Nothing);
    assert_eq!(chip.nvic.read(0xD9C, 0), Some(RAM + 0x40 + 2));
    assert_eq!(chip.nvic.read(0xDB8, 0), Some(shape(3, 4)));
}
