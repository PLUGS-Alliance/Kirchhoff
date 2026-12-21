# A Cortex-M4 that reads its chip from a file

A processor, its interrupt controller, its tick timer and two kinds of watchdog, in Rattle. No chip is written into the code. [`chips/`](../chips/) has a file for each one, and `Chip::new` builds the chip from it: interrupts, priority bits, memories and their addresses, clock, and each part with its kind.

**State: checked, not proved.** The code can't corrupt memory. No specification says that it is a Cortex-M4. What says so is the comparison with Renode in [`cortexcheck/`](../cortexcheck/README.md), and 14 tests here for what Renode can't answer.

| File | What it holds |
|---|---|
| `decode.rs` | Bits to one of 108 kinds of instruction |
| `cpu.rs` | What each kind does, and how an exception is entered and left |
| `nvic.rs` | Priorities, masks, pending and active exceptions, the system control registers, the tick timer |
| `watchdog.rs` | ST's independent watchdog and the reload-request kind that Nordic uses |
| `facts.rs` | Reads and checks a chip's file |
| `tests.rs` | Values worked out by hand from Arm's rules |

**The model never guesses.** Where it can't know what the chip would do, it stops, and `Chip::halt` says why. That covers the floating-point unit, the memory protection unit, coprocessors that are on, and bits that Arm calls unpredictable.

## Choices, and why

- **Written by hand, not generated.** The plan was to generate it from Arm's machine-readable specification. As far as we found, Arm's open release covers the A profile only, and this processor is of the M profile.
- **Beside `chip/`, not in its place.** `chip/` is one STM32G431, and the device still runs on it. It can go once the G431's other parts are kinds here.
- **Three chips.** The device uses the STM32G431. The STM32F407 and the nRF52840 are there only to show that nothing leans on it: other interrupt counts, three priority bits, flash at 0, no bit band, another kind of watchdog.
- **An exclusive store succeeds** after any exclusive load, at whatever address. Arm leaves the size of the marked area to the chip's maker.

## Not done yet

- **The device does not run on it.** Clocks, timers, converters, pins and flash programming are missing. ST's reference manual, RM0440, has been read for them.
- **Arm's manual was read after the code was written.** On 21 December 2026 we held the rules against the Armv7-M Architecture Reference Manual, DDI 0403E.e. One was wrong and is fixed: an unsigned halfword load from beside the program into register 15 is unpredictable, and we did nothing. The manual doesn't say whether the pending exception shown in ICSR leaves out what BASEPRI holds back, so that rule stays an estimate. The manual isn't in this repository.
- **Some chip figures are still from memory.** In the files for the F407 and the nRF52840 they carry the mark E or ?.
- The floating-point unit and the memory protection unit.
- Time: flash wait states and the clock tree. The tick and the watchdogs count, but a program's own speed isn't refereed.
- Nothing outside has checked bus faults, sleep (`wfi`, `wfe`) or `bkpt`.
- No proof. The first one worth having is small: the exception picked is always the most urgent one that waits and is enabled, and the lowest number on a tie.
