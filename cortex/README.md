# A Cortex-M4 that reads its chip from a file

A processor, its interrupt controller, its protection unit and tick timer, two kinds of watchdog, and the parts of ST's G4 family that our device uses, in Rattle. No chip is written into the code. [`chips/`](../chips/) has a file for each one, and `Chip::new` builds the chip from it: interrupts, priority bits, memories and their addresses, clock, and each part with its kind.

**State: checked, not proved.** The code can't corrupt memory. No specification says that it is a Cortex-M4. What says so is the comparison with Renode in [`cortexcheck/`](../cortexcheck/README.md), and 47 tests here, most of them for what Renode can't answer.

| File | What it holds |
|---|---|
| `decode.rs` | Bits to one of 108 kinds of instruction |
| `cpu.rs` | What each kind does, and how an exception is entered and left |
| `nvic.rs` | Priorities, masks, pending and active exceptions, the system control registers, the tick timer |
| `mpu.rs` | Arm's memory protection unit |
| `watchdog.rs` | ST's independent watchdog and the reload-request kind that Nordic uses |
| `clocks.rs`, `flash.rs` | ST's G4 clocks, supply, reset causes and gates; the flash's waits, its programming and its keys |
| `timer.rs`, `converter.rs`, `pins.rs`, `amplifier.rs` | ST's G4 timers, converters, ports and amplifier |
| `parts.rs` | Joins the parts to each other: gates, triggers, interrupts, pins |
| `board.rs` | What is outside the chip: a crystal, a reference, and a voltage with its resistance at a pin |
| `flaws.rs` | The ways in which a check bends the parts on purpose |
| `facts.rs` | Reads and checks a chip's file |
| `tests.rs`, `part_tests.rs` | Values worked out by hand from Arm's manual, and from ST's, each with its section |

**The model never guesses.** Where it can't know what the chip would do, it stops, and `Chip::halt` says why. That covers the floating-point unit, coprocessors that are on, bits that Arm calls unpredictable, and what ST says that software must not do, such as changing a converter's settings while it runs.

## Choices, and why

- **Written by hand, not generated.** The plan was to generate it from Arm's machine-readable specification. As far as we found, Arm's open release covers the A profile only, and this processor is of the M profile.
- **Beside `chip/`, not in its place.** `chip/` is one STM32G431, and the device still runs on it. It can go once the whole device's bench runs on this one.
- **Three chips.** The device uses the STM32G431. The STM32F407 and the nRF52840 are there only to show that nothing leans on it: other interrupt counts, three priority bits, flash at 0, no bit band, another kind of watchdog.
- **An exclusive store succeeds** after any exclusive load, at whatever address. Arm leaves the size of the marked area to the chip's maker.

## Not done yet

- **The device's bench doesn't run on it.** The device's own program does, on two sines and four fixed voltages: see below. The circuit around it isn't joined yet.
- **Renode can't check everything in the G4's parts.** It has no model of this family's clocks, supply, flash controller, amplifier or trigger wiring, and none of the time that a conversion takes. Only our own tests hold those, and we wrote both sides.
- **Six figures of the G431's file are from memory of its data sheet,** which hasn't been read: how long a write to the flash takes, and five of the converters'. They carry the mark E. So do the pins that each timer can drive.
- **Left out of the parts, and the model stops there:** direct memory access, serial ports, capture and encoder modes of the timers, brakes and dead time, and the converters' watchdogs, offsets, pairs and long queues.
- **Arm's manual was read after the code was written.** On 21 December 2026 we held the rules against the Armv7-M Architecture Reference Manual, DDI 0403E.e. One was wrong and is fixed: an unsigned halfword load from beside the program into register 15 is unpredictable, and we did nothing. The manual doesn't say whether the pending exception shown in ICSR leaves out what BASEPRI holds back, so that rule stays an estimate. The manual isn't in this repository.
- **Some chip figures are still from memory.** In the files for the F407 and the nRF52840 they carry the mark E or ?.
- The floating-point unit.
- **A program's own speed isn't refereed.** Each instruction takes the clocks that Arm gives. The flash's waits are not added: the model only stops when too few are set. So a program from flash runs a little faster here than on the chip.
- Nothing outside has checked bus faults, sleep (`wfi`, `wfe`) or `bkpt`.
- No proof. The first one worth having is small: the exception picked is always the most urgent one that waits and is enabled, and the lowest number on a tie.

## The device's own program on it

`cortexcheck firmware stations/firmware-on-cortex.json FOLDER` runs the micro-inverter's program, as it is built for the chip, for two seconds of the chip's time. The voltages at the pins and what is expected are in [the station](../stations/firmware-on-cortex.json).

| Program | Result |
|---|---|
| Until 21 December 2026 | **Failed after 2.9 ms.** It switched converter 2 on about 7 processor clocks after its calibration. ST asks for four of the converter's clocks, 16 here (RM0440, section 21.4). The compiler had unrolled the program's wait into five `nop`s |
| As it is now | Passes: 39,941 control ticks in 2 s, no restart, no fault. The wait's loop is in the chip's own instructions, so no compiler can shorten it |

Two other models let the old program through. Renode's converter is our own stand-in, which doesn't have ST's rule. [`chip/`](../chip/README.md) counts each instruction at its slowest, which is right for a tick that has to end in time and wrong for a wait that has to last. So `//firmware_planted` now starts every changed program on this model too, and one of its cases is the old wait.
