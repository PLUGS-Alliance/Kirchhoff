# How fast the simulations run, and what makes them faster

Measured on 22 December 2026 for the brief "make the simulations 10x, then 100x faster", on the branch `sim-speed`, which starts at 9caa927. Rule for all of it: a faster way counts only if it gives the same answers, bit for bit.

**The trip on the chip model, the slowest station, now takes 1.5 times less CPU and 1.9 times less time on the clock, with the same answers.** The short trip took 2,037 s before and 1,068 s after, both at the same time on the same busy machine. The full trip, all 23,232 runs, gives the committed `trip.json` byte for byte.

**A station whose inputs did not change now answers in a tenth of a second.** `firmware` took 1,010 s and then 0.07 s, with the same files. That is the only way here to 100x with the same answers, and it helps only what a change leaves alone.

**For a change to the control, 10x on this machine is out of reach with the chip in the loop.** It takes more cores: about 35 for 10x and 350 for 100x, by estimate.

## Where the time goes

The machine is an i9-13900H with 20 threads. Other sessions worked on it all night. "Load" is how many threads wanted to run at the time; over 20, everybody waits. So compare CPU seconds. Clock times say what a person waited.

"Before" is 9caa927. The device is the micro-inverter with BC Hydro's settings. "Full run" is the clock time in the full run of 21 December (`runs/2026-12-21-rerun/logs/`), where several steps shared the machine.

| Station or check | Before, CPU s | Before, clock s | Load | After, CPU s | Full run, clock s |
|---|---|---|---|---|---|
| `trip` on the chip | about 20,000, estimate | | | 13,561 | 3,903 |
| `trip-quick` on the chip | 4,023 | 2,037 | 90 to 175 | 2,637 | 969 to 2,269 for each other profile |
| `trip-quick`, code as compiled, no chip | 320 | 199 | 103 to 114 | | |
| `trip-planted`, 24 changes to the control's settings | 7,192 | 2,086 | 40 to 103 | 9 % fewer instructions; it ran on the slow cores, so its seconds don't compare | not in it |
| `trip-deep-short` | 596 | 337 | 125 to 155 | 567 | 173 to 317 |
| `trip-deep-motor-short` | 331 | 80 | 33 to 40 | | 88 to 152 |
| `firmware` on the chip | 340 | 1,702 | 114 to 126 | 170 | 296 to 326 |
| `jump` | not run whole | | | | 170, and 419 to 653 for each other profile |
| `jump-quick` | 314 | 269 | 130 to 155 | 293 | |
| `house` | 688 | 325 | 105 to 130 | 661 | 54, and 183 to 278 |
| `house-quick` | 121 | 131 | 140 to 155 | 112 | |
| `sun` | 190 | 234 | 100 to 120 | 186 | 33 |
| `relay` | 78 | 56 | 100 to 120 | 72 | 6, and 23 to 47 |
| `wave` | 104 | 58 | 100 to 120 | 89 | 9 |
| `board`, a design check | 555 | 2,876 | 45 to 130 | 557 | 1,295 |
| `heat` | 169 | 611 | 80 to 135 | 161 | 39 |
| `heat-planted` | over 930, stopped before its end | | | | not in it |
| `factory`, a design check | 0.7 | 7 | 105 | 0.8 | 5 |
| `schematic`, a design check | 0.01 | 0.2 | 49 | | 0 |
| `circuit`, a design check | 43 | 287 | 105 to 130 | 44 | 38, after 511 in ngspice |
| heat by ngspice (`heat-deck`, `heat-answer`) | 0.8 for the deck | 2 | 105 | 0.8 | 2, after 106 in ngspice |

The other checks and the ngspice stations are not touched by this work. Their clock times at a load of 130 to 150, one worker each: `completeness` 0.3 s, `small` 2 s, `materials` 4 s, `papers` 4 s, `sensing` 4 s, `surge` 22 s, `weld` 24 s, `unplugged` 50 s, `closing` 64 s, `noise` 132 s, `broken` 186 s, `loads` 446 s. ngspice runs in a container, so its CPU does not show in these figures. In the full run all nine circuit stations took 218 s together. `stage` and `ratings` are hand formulas inside the other checks, `firmware-settings` is read as the program is built, and `heat-estimate` runs only for a hand-in; I did not time these four.

A full run took 82 minutes. Its lane "on the chip" took 65 of them, so nothing else that gets faster makes the whole run shorter until the chip's lane does.

### The hot spots of the slowest three

By machine instructions, sampled:

| Station | Before | After |
|---|---|---|
| `trip` on the chip | the chip's instructions one by one 56 %, its timers, converters and pins 25 %, the circuit 13 % | instructions 47 %, timers, converters and pins 22 %, the circuit 22 % |
| `board`, its first 75 s | | does a part or a track run into another (`jammed`, `tangle`, `clash`) 90 % |
| `jump`, no chip | | the circuit's step 71 %, the sines and cosines 27 % |

The chip takes only about 30 instructions in each 2 µs step of the circuit. So there is no long stretch of program to run fast, and each step pays for going in and out of the chip.

## What was tried

Each one was run on a real station against the program as it was.

| Route | Gain | Same answers? | Kept |
|---|---|---|---|
| A faster chip model: plain instructions made ready in stretches, conversions done when somebody looks, values that come up again not worked out again | 1.5 times less CPU on `trip-quick`, 2.0 on `firmware` | Yes, and the same chip state after every step | Yes |
| Each thread takes the next run, in place of a fixed sixteenth of them | 1.6 times less clock time on `relay-quick` at a load of 90, no less CPU | Yes | Yes |
| Kept answers: a station whose inputs did not change is not run | `firmware` 1,010 s to 0.07 s, `trip-quick` without the chip 87 s to 0.07 s, `relay-quick` 10.9 s to 0.13 s, `factory` 12.4 s to 0.56 s | Yes | Yes, off unless asked for |
| Other build settings (the whole program as one) | 4 % less CPU | Yes | No, too little |
| The same source through Rust's own compiler | none | **No**, other last bits | No |
| Cutting the circuit's step into small functions | none, 5 % more instructions | Yes | No |
| Four runs side by side in wide instructions, on the circuit's equations alone | 2.2 times | Yes | No. The circuit is a fifth of the chip run, so the station would gain a tenth |
| The graphics card, on the circuit's equations alone | 11 to 14 times one core, with 8,192 runs at once | Yes with 64 and 1,024 runs; not compared with 8,192 | No. 16 threads do as much, and the chip is not in it |

The last two are a kernel of the equations with no control tick, motor, varistor or chip.

## How we know that the answers are the same

- **Every step of the chip.** With `probe` set, the chip folds its cycle count, instruction count, registers, flags, pins and noise into one number after each 2 µs step. Over 192 runs of the trip, 2.9 billion instructions, the number is the one that the old program gives, for each run.
- **A guard that stays.** The station `trip-bits-few` (16 runs, about 20 s of CPU) runs the chip both the short way and the long way, one instruction at a time, and fails if they part. `trip-bits` does it with 192. My own first fast loop could run one cycle past an interrupt. The answers of 16 runs were the same and hid it. The guard, tried on that very bug, fails all 16.
- **Planted faults in the firmware.** All 54 cases of `tests/firmware-faults.json` were built and run on the old and the new chip model, 16 trip runs each. All 54 behave the same at every step, the two that don't start among them. So what a station refuses on the old model, it refuses on the new one. I did not run `//firmware_planted` itself, which takes hours here.
- **Damaged programs.** 28 copies of the firmware with bits flipped or words swapped at random: the same behaviour, the same crash.
- **Planted faults in the control.** `trip-planted` gives the same 24 lines on both programs, with the same figures: 8 faults caught, 6 missed, 10 sound changes passed. The 6 misses are in the program as it was (see below).
- **Whole stations**, old against new, words and files: `trip-quick` and `firmware` on the chip, `wave-quick` on the chip, and `relay`, `wave`, `house`, `sun`, `heat`, `circuit`, `factory`, `heat-deck`, `circuit-decks`, `trip-deep-short`, `jump-quick`, `house-quick`, `sun-quick`. `board` gives the same files, and the same words but for the seconds that it prints of itself.
- **The full trip.** All 23,232 runs with the new program, on the firmware image that the committed result was made with (sha256 fd97d08c…): `trip.json` and `worst-island.json` are the committed files, byte for byte, over 461 million ticks. It took 3,585 s on the clock and 13,561 CPU s, at a load that fell from 120 to 46. The old program was not run whole beside it. Its 20,000 CPU s are the short trip's, scaled up.
- **Not run again:** the trip under the other three profiles, the whole `jump`, the other `trip-deep` stations and `trip-healthy`. `heat-planted` was stopped after 69 minutes, before its end. They use the same code.
- `//twin` builds with its proofs. `chip/` has none, as before.

## Getting quick answers

**Keep the answers.** Name a folder, and each station keeps what it answered:

```bash
KIRCHHOFF_KEPT=out/kept bazel-bin/twin/twin devices/micro-inverter.json relay-quick out
```

While a station runs, the twin notes each figure of the device file and each file that it reads. The next time, the answer is taken if this very build was asked for the same station and all of those are the same. Nobody keeps a list of who reads what.

**Ask what a change touches, before running anything:**

```bash
KIRCHHOFF_KEPT=out/kept bazel-bin/twin/twin devices/micro-inverter.json kept:relay-quick,factory,trip out
```

It says for each station whether its answer still holds and how long it took, or which figure changed. So an agent can choose what to run. Of the device file's 30 sections, `factory` reads 2, `heat-deck` 4, `schematic` 9, `trip`, `house`, `relay`, `wave` and `sun` the same 14, and `firmware` 18.

Two edits, tried on nine kept answers:

| Changed | Has to run | Still holds |
|---|---|---|
| `box.cell` | `heat-deck` | the other eight, `firmware` and `trip-quick` among them |
| `control.push` | `firmware`, `trip-quick`, `house-quick`, `relay-quick`, `sun-quick`, `wave-quick`, `circuit-decks` | `schematic`, `heat-deck` |

**Take a first look without the chip.** Leave out the program's folder, and the trip runs the control code as compiled. This is a quick estimate and never the grade: on the short trip it took 320 CPU s against 4,023, and gave the same verdict but other figures. The longest island lived 60.4 ms against 69.2, distortion was 3.88 % against 3.97, and 1 of 500 healthy runs was cut off against none.

**Build without the proofs while the code changes.** `bazel build //twin:twin.trial` took 51 s, where `//twin` took 7 to 10 minutes on the busy machine. No run that counts uses it.

Limits of the kept answers:

- Another build of the twin shares no answer with this one, so a change to the twin's own code runs everything.
- A change to the control or the firmware runs the trip again, whole.
- `KIRCHHOFF_KEPT_CHECK=1` runs the station anyway and stops with 2 if a kept answer isn't what comes out. Do that before a grade that goes outside.
- A kept answer costs a hash of each file it read. The circuit check reads 12 GB, and I did not try that one.
- `//fullrun` does not use it yet. The folder can be deleted at any time.

## What gets to 10x and to 100x

In order of what it gives for the work. "Estimate" means that I did not measure it.

1. **Kept answers in the full run: 100x and more for each station that a change leaves alone.** Built in the twin. Left to do: `//fullrun` and `runview` have to name the folder, and the ngspice stations need the same. Nothing for a change to the control.
2. **A quieter machine: up to about 5x on the clock, for nothing.** Tonight a trip got 3 or 4 of the 20 threads, and `firmware` waited 1,702 s for 340 s of work. One queue for the heavy runs of all sessions would give each its turn. Estimate.
3. **More cores: 10x and even 100x for any change, with the same bits.** The full trip is 23,232 separate runs of about half a CPU second each, and only the 8 rounds of its climb wait for each other. Against the 3,903 s of the last full run, 10x takes about 35 cores and 100x about 350, each as fast as a thread here and with nothing else to do. Estimate, from the CPU seconds of the full trip above. It takes rented machines and David's yes, and the bits have to be compared on that machine first.
4. **The firmware turned into native code ahead of time: at most 1.8x more.** Estimate. The rest of the time is the circuit, the converters and the pins, which no faster chip helps. It would cut the cores of point 3 by the same factor, and the guard would check it.

What can't get there with the same answers:

- **100x for a changed control on this one machine, or 10x from the program alone.** With the chip's instructions free of cost, less than 2x is left.
- **The graphics card here.** It has 4 GB and does what 16 threads do. The chip model is not written for it. A larger card may help the runs without the chip, which are not the grade.
- **Longer steps, fewer runs, a simpler circuit.** Each is faster and each gives other answers. Not done.

## Found on the way, in the program as it was

- **`trip-planted` misses 6 of 14 planted faults in the control's settings and exits 1.** No push at all, a push without feedback, feedback ten times too weak, a push that swaps its sign once a second, a ceiling that the gain can reach, and the mains' own time followed at once: all six pass the trip. The full run leaves this station out, and I found no record of the misses. It is the old program's result, not made by this work.
- **`wave-quick` on the chip sends 100.22 % of its rated power at full sun, and the limit is 100.** The full run does this station without the chip, where it passes with 99.7 %.

## Choices made here

- **The kept answers live in the twin**, since a Rattle program can't start another, and only the station knows what it read.
- **Off by default**, so no run that counts takes a kept answer by surprise.
- **The key is each figure that was read**, not the whole device file. A change to the box runs no trip.
- **An answer that names its own folder** is good for that folder only.
- **Stopped at 1.5x on the chip loop.** Its floor is near, and more cores give more for less.
- **The probe and the long way stay in the chip.** They cost nothing when off, and they are what makes the next speed-up safe to try.
