# The firmware

The program for the inverter's chip, an STM32G431KB. It is a real image for the real part: about 11 KB that starts from reset, sets up the clocks, the timers, the converters and the pins, and runs the control code 20,000 times a second in an interrupt, above a small kernel with three tasks and a watchdog.

**It never ran on a real chip.** It ran on `chip/`, our own model of one, and on Renode, which has a processor that we didn't write ([`renode/`](../renode/README.md)). Renode found that the kernel's timer could hold back its first beat past the watchdog, and that is mended. Don't put it into anything that meets the mains.

## Where the parts come from

| Part | From | Checked how |
|---|---|---|
| `guard.rs`, `jump.rs`, `relay.rs`, `track.rs`, `wave.rs` | The build ([`firmware_build/`](../firmware_build/README.md)) takes them from the Rattle crate `control/` and leaves out the contracts | Proved in Rattle, for this computer. On the chip's model, each tick runs a second time beside Rattle's own build, and both have to give the same orders |
| `settings.rs` | The twin writes it from the device file: the pins, the clocks, every limit, and the four settings profiles' windows in `PROFILES` | The schematic check looks at the same pins |
| `main.rs`, `kernel.rs`, `registers.rs` | Written here | Tested in the firmware station and the trip station. Nothing here is proved |

Rattle makes code for x86-64 Linux alone, so Rust's compiler makes the code for the chip. The build needs Rust with its component `rust-src`, and nothing from the network. It writes `firmware.bin`, `symbols.json` and `release.json` into the folder it is given.

```bash
bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //twin //firmware_build:build //firmware_build:release
bazel-bin/firmware_build/build bazel-bin/twin/twin out/firmware
```

To build it anew, twice, each time with its own Rust library, and compare it with the kept record:

```bash
bazel-bin/firmware_build/release bazel-bin/twin/twin --record results/micro-inverter/release.json
```

## What it does

| What | How |
|---|---|
| Clock | An 8 MHz crystal, multiplied to 170 MHz. If the crystal stops, the chip turns to its own clock and the program turns the drivers off |
| Each 50 µs | A timer starts both converters. Four voltages are read once: both mains wires, the panel and the link. The current is read 32 times for a mean. The interrupt gives the orders about 7 µs later |
| The two relays | Off at reset, after a crash and while anything is wrong. After the wait, each contact closes alone for a moment. If the link fills, the other has welded, and the program stays off. Then both close just before a crossing of the mains |
| A start | Five minutes of slow rise to full power |
| An island with a motor | Each crossing of zero is timed to a part of a tick. If the crossings drift from the time it has learnt, the program asks: half the current for six half-cycles, and then twenty at rest. Three cycles in a row, each more than 16 us longer than the last, and it stops |
| The sun | A tracker holds the panel at a voltage and moves it a little at a time to where more power goes out |
| A voltage jump | 33 readings in a row over 120 % of the peak, at the mains or at the link, and the power stage stops. One reading of the mains over 122 %, or a half-cycle with no crossing of zero, and no power is given until a half-cycle was good. A second time before that, and it stops |
| The two switches at the panel | Two timers, half a period apart |
| `watch`, each millisecond | Reads the thermistor, and feeds the watchdog if the control interrupt and the slowest task are alive |
| `read_over` | Reads the whole program about eight times a second, and holds the drivers off if a bit of it or a stack's end changed |
| `lamp` | Slow blinks while it waits. While it feeds, it is lit with a short wink for each tenth of the rated power. For a fault it gives a number: 1 for the line's contact, 2 for the neutral's, 3 for both, 4 for one that never closes, 5 for heat, 6 for a damaged program, 7 for a chip that was never locked, 8 for no settings profile |
| The settings profile | Four in one program: BC Hydro, Hydro-Québec, FortisAlberta and Hydro One, each with its window and a count of readings for each band of its table. The first start of a locked chip reads a wire link at the factory header J3: IO or CK, to G or to V. It writes its choice to the chip's one-time area, and every later start reads that record alone. No link, two links, a record that doesn't read right, or a chip that isn't locked yet: no profile, 8 on the lamp, and it never feeds the wires. The firmware test station tries nine changes after the first start, and none changes the profile. Zeros over the record, which the flash allows, leave no profile |
| A pause | Where a profile says so, under 51 % of the voltage and from 109 % on: no power, the relays stay closed, and the inverter keeps in step with the mains. The first good half-cycle ends it, and the power comes back at once. If the profile's count runs out first, it trips. Hydro-Québec's profile pauses; the other three don't |
| The chip's lock | The factory shuts the debug port for good, protects each page from writing and fixes the place that the chip starts from. The program looks at the three at each start. If one is missing, it gives 7 on the lamp and never feeds the wires |
| The limits | The memory protection makes them read-only as soon as they are set. The controller's own memory is open to the control interrupt alone. A write from anywhere else is a fault, and the drivers are off 0.04 ms later |
| Any fault | Drivers off, and then the watchdog starts the chip again. It waits its five minutes as if new |

## What is missing

- No check of the converters against each other, no way to talk to it, and no update.
- We didn't read ST's manual RM0440 or its list of the chip's errors. The registers come from ST's header file and datasheet. Two settings were from memory, 4 waits for the flash at 170 MHz and which value of a supply bit gives the stronger supply, and ST's HAL sources agree with both. What the lock's levels mean is from memory too. The places of its bits are from the header file. So is the one-time area: its place, its size, the double word, and that zeros can go over a written one. The strap at J3 uses the debug port's two pins, which a locked chip no longer needs; nobody tried that on a real one.
