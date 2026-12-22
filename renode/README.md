# The firmware on Renode

[Renode](https://github.com/renode/renode) is a chip emulator that Antmicro makes, and that we didn't write. It runs the same bytes as [`chip/`](../chip/README.md), on its own model of the processor. Where the two agree, a fact that we got wrong in both places is less likely. Where they differ, one of them is wrong, or the program leans on something that the manual leaves open.

```bash
sh renode/check.sh RENODE FIRMWARE_FOLDER [SECONDS]
```

`RENODE` is the launcher of Renode 1.17.1, portable (`renode-1.17.1.linux-portable.tar.gz` from its releases page, 72.8 MB). `FIRMWARE_FOLDER` is what the firmware's build, [`firmware_build/`](../firmware_build/README.md), makes. A simulated second takes about two minutes. The check passes if the watchdog never restarts the chip and nothing faults, the control interrupt runs 20,000 times a second, and the program holds the drivers off with lamp code 7, because a chip in Renode is one that the factory never locked.

## What it found

**The program restarted 250 times a second, and our model didn't see it.** The kernel set the reload of its 1 ms timer and turned it on, but never cleared its count. Arm leaves that count unknown after a reset. Renode starts it at its largest, so the first beat came after 2^24 cycles, about 99 ms. The watchdog bites after 4 ms, so the chip started again before a task ever ran. Our model started the first beat from the reload. Whether a real chip loops depends on what its count holds at power-up.

- **The program** now clears the count before it starts the timer, as Arm's manual asks. It also clears the lowest bit of each task's first address before it puts it in the task's frame. A return from an exception to an odd address is left open by the manual, and neither emulator checks it.
- **Our model** now takes the largest count until the program writes one, and puts "the kernel's timer starts with its count never cleared" on its list of misuse. A return from an exception to an odd address goes on that list too. Each has a planted fault in `tests/firmware-faults.json`, which [`firmware_planted/`](../firmware_planted/README.md) plants, and both are caught.

On 21 December 2026 the script expected HOLD 4 and failed a sound program: since the settings profiles came, a chip that isn't locked also has none, so HOLD is 4 + 8 = 12. The script now asks for 12.

With the fixed program, over 2 simulated seconds on Renode:

| | Renode | `chip/` |
|---|---|---|
| Restarts by the watchdog | 0, where the old program had 250 in 1 s | 0 |
| Control interrupts | 39,999, so 20,000 a second | 20,000 a second |
| Faults | none: CFSR and HFSR read 0 | none |
| Chip not locked | lamp code 7, drivers off throughout | the same |
| Memory protection | the two regions as the program sets them, and no fault in 120,000 openings | modelled |
| Program check (`read_over`) | the sum holds | the sum holds |
| A crystal that never starts | the program waits for it forever, before the watchdog starts: drivers off, lamp dark, no code | not tried. See open gap 28 |

The register values that the program writes, for the clock, the flash's waits, the timers and the converters, agree with ST's CMSIS header and its HAL sources. That settles two figures that `firmware/README.md` gave from memory: 4 waits at 170 MHz, and which value of the supply bit gives the stronger supply.

## What is still ours

Renode has no STM32G4. [`g431kb.repl`](g431kb.repl) describes the chip with Renode's own processor (Cortex-M4F), interrupts, SysTick, memory protection, ports, two timers and watchdog. [`G4StandIns.cs`](G4StandIns.cs) stands in for the rest, written from ST's header and HAL sources:

| Part | What the stand-in does |
|---|---|
| Clocks (RCC) | Each ready flag is set as soon as its source is turned on: no time for the crystal or the loop to settle |
| Flash interface | The option bytes of a chip that the factory didn't lock. They are the same figures as in our model, so not a second opinion |
| Power, amplifier | Registers that read back what was written |
| TIM6 | Counts and starts the converters |
| Converters | Each conversion takes its sampling time and 12.5 cycles. The wires see a 60 Hz wave about the middle of the range, and the rest stand still |

So the processor is checked by somebody else's model, and the parts round it are not. Nothing here shows timing: Renode doesn't count cycles as a chip does.

## A real chip

A NUCLEO-G431KB carries our very part, an STM32G431KBT6, with a debug probe on the board. Digi-Key Canada listed it at CA$30.30 on 20 December 2026, with 2,112 in stock. Two changes before it runs this program:

- Open the bridges SB2 and SB3. As it ships, they tie PB7 (a relay) to PA5 and PA15 (a switch) to PA6.
- Its crystal is 24 MHz, not 8. Close SB9 and SB10 to connect it, and build the program with the loop's divider at 6 instead of 2. That is another image, with its own SHA-256. As it ships, the released image should wait in its clock set-up, drivers off, as on Renode with no crystal.

Then flash `firmware.bin`, not the ELF, because the bin carries the check sum. Watch the lamp (PB0), DISABLE (PA10), the four switch pins and the two relay pins with a logic analyser. They should behave as in the table above. Power it up 20 times, and look for a restart every 4 ms.

**Never set the readout protection to level 2 on a test board.** It shuts the debug port for good, which is what the factory's lock does on purpose. The program never sets it: it reads the option bytes and has no register to write them.
