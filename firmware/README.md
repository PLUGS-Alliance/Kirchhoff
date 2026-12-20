# The firmware

The program for the inverter's chip, an STM32G431KB. It is a real image for the real part: 7.5 KB that starts from reset, sets up the clocks, the timers, the converters and the pins, and runs the control code 20,000 times a second in an interrupt, above a small kernel with three tasks and a watchdog.

**It never ran on a real chip.** It ran on `chip/`, our own model of one. Don't put it into anything that meets the mains.

## Where the parts come from

| Part | From | Checked how |
|---|---|---|
| `guard.rs`, `wave.rs` | `build.py` takes them from the Rattle crate `control/` and leaves out the contracts | Proved in Rattle, for this computer. On the chip's model, each tick runs a second time beside Rattle's own build, and both have to give the same orders |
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
| Each 50 µs | A timer starts both converters. Three voltages are read once, the current 32 times for a mean. The interrupt gives the orders about 7 µs later |
| The two switches at the panel | Two timers, half a period apart |
| `watch`, each millisecond | Reads the thermistor, and feeds the watchdog if the control interrupt and the slowest task are alive |
| `read_over` | Reads the whole program about eight times a second, and holds the drivers off if a bit of it or a stack's end changed |
| `lamp` | Blinks |
| Any fault | Drivers off, and then the watchdog starts the chip again. It waits its five minutes as if new |

## What is missing

- **Nothing follows the sun.** The current to send out is a fixed number in RAM, which the twin sets.
- No limit on direct current into the mains, no check of the converters against each other, no relay to open, no way to talk to it, and no update.
- We didn't read ST's manual RM0440 or its list of the chip's errors. The registers come from ST's header file and datasheet. Two settings are from memory: 4 waits for the flash at 170 MHz, and which value of a supply bit gives the stronger supply.
