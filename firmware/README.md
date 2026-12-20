# The firmware

The program for the inverter's chip, an STM32G431KB. It is a real image for the real part: about 11 KB that starts from reset, sets up the clocks, the timers, the converters and the pins, and runs the control code 20,000 times a second in an interrupt, above a small kernel with three tasks and a watchdog.

**It never ran on a real chip.** It ran on `chip/`, our own model of one. Don't put it into anything that meets the mains.

## Where the parts come from

| Part | From | Checked how |
|---|---|---|
| `guard.rs`, `jump.rs`, `relay.rs`, `track.rs`, `wave.rs` | `build.py` takes them from the Rattle crate `control/` and leaves out the contracts | Proved in Rattle, for this computer. On the chip's model, each tick runs a second time beside Rattle's own build, and both have to give the same orders |
| `settings.rs` | The twin writes it from the device file: the pins, the clocks and every limit | The schematic room checks the same pins |
| `main.rs`, `kernel.rs`, `registers.rs` | Written here | Tested in the firmware room and the trip room. Nothing here is proved |

Rattle makes code for x86-64 Linux alone, so Rust's compiler makes the code for the chip. `build.py` needs Rust with its component `rust-src`, and nothing from the network.

```bash
python3 firmware/build.py bazel-bin/twin/twin out/firmware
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
| `lamp` | Slow blinks while it waits. While it feeds, it is lit with a short wink for each tenth of the rated power. For a fault it gives a number: 1 for the line's contact, 2 for the neutral's, 3 for both, 4 for one that never closes, 5 for heat, 6 for a damaged program, 7 for a chip that was never locked |
| The chip's lock | The factory shuts the debug port for good, protects each page from writing and fixes the place that the chip starts from. The program looks at the three at each start. If one is missing, it gives 7 on the lamp and never feeds the wires |
| The limits | The memory protection makes them read-only as soon as they are set. The controller's own memory is open to the control interrupt alone. A write from anywhere else is a fault, and the drivers are off 0.04 ms later |
| Any fault | Drivers off, and then the watchdog starts the chip again. It waits its five minutes as if new |

## What is missing

- No check of the converters against each other, no way to talk to it, and no update.
- We didn't read ST's manual RM0440 or its list of the chip's errors. The registers come from ST's header file and datasheet. Two settings are from memory: 4 waits for the flash at 170 MHz, and which value of a supply bit gives the stronger supply. What the lock's levels mean is from memory too. The places of its bits are from the header file.
