# How fast the simulations run, and what makes them faster

Two rounds of work, both on 22 December 2026. The second is first here. Rule for both: a faster way counts only if it gives the same answers, bit for bit.

# The second round

For the brief "make the tests another 5 to 10 times faster, so that hour-long tests stay inside a quick loop", on the branch `sim-speed-2`, which starts at `sim-speed` (f6741ae).

**Of the three tests that took an hour, `heat-planted` now takes a minute. The other two, the trip on the chip and the planted firmware, are 1.4 to 1.6 and 1.3 times faster, not 5: they need more cores or a quiet machine.** `board`, near the hour on a bad day, is 7.7 times faster. All of it with the same answers.

| Test | On the clock before | Now | Gain in work | How the gain was measured |
|---|---|---|---|---|
| `heat-planted`, 17 cases | 46 min, and never let finish before today | 65 s | 8.5x | CPU seconds, 1,274 and 150 |
| `heat` | 332 s | 37 s | 8.5x | cycles, side by side |
| `board` | 10 to 48 min | 3 to 5 min | 7.7x | cycles, 1,224 and 159 thousand million |
| `firmware` | 665 s | 150 to 190 s | 1.1x | CPU seconds. The two clock times are from this round, before and after its trials were spread over the threads, at about the same load |
| `trip` on the chip, 23,232 runs | 65 min | 35 min, beside other runs | 1.4 to 1.6x | CPU seconds 13,561 and 9,923, at different loads; about 1.6 by cycles, part of it estimated |
| `firmware_planted`, 54 programs | 68 min | 51 min, beside other runs | 1.3x | estimate: 87 million million cycles measured, against about 113 from the old cost of its parts |
| `trip-quick` on the chip | 183 s | 101 s | 1.47x | cycles, one after the other |

"Before" is the end of the first round, unless the row says otherwise. The gain in work is what holds on any day. The clock depends on what else runs: 25 to 90 threads wanted this machine's 20 all morning, some of them for this work.

## The tests that take longest

"Hour-long" can mean two things, and both are here.

**An hour on the clock**, in the last full run or the last time that somebody ran it:

| Test | Clock | What it's made of |
|---|---|---|
| `firmware_planted` | 68 min | 53 changed programs. Each is built and runs `firmware`. The 15 that pass it run `trip-quick` on the chip, two at a time, and those 15 are most of the time |
| `trip` on the chip | 65 min | 23,232 runs of half a second each |
| `heat-planted` | over 69 min | 17 boxes with something wrong, each with its heat worked out. It's not in the full run |
| `trip-quick` for each other profile | 16 to 38 min | 5,304 runs |
| `trip-planted` | 35 min | 24 changed controls, 5,904 runs each, no chip. Not in the full run |
| `board` | 22 to 48 min | placing the parts, laying the tracks, spreading the heat |

A full run took 82 minutes, and 65 of them were the lane "on the chip". So a full loop costs what the chip's trip costs, and nothing else can shorten it. With `heat-planted`, `firmware_planted` and `trip-planted`, which the full run leaves out, a loop that runs everything took about four hours if they went one after the other.

**An hour inside the simulation:**

| What | How it's done | Cost now |
|---|---|---|
| Heating until nothing changes, which takes a real box hours | `heat` solves for the end directly and takes no steps through time | 15 CPU s for all of its cases |
| The real program through its five minutes of good mains, in `firmware` | the chip model alone, 309 s of it | about 46 CPU s |
| An hour of the program on the chip in the full circuit. No station asks for that today | one run, 2 µs at a time. It can't be split over cores | about 25 min on one core, estimate from the trip's cost for each tick. It was about 50 before the first round |

If a test comes that heats a box over hours *with* the circuit running, it should take the losses from a short run of the circuit and step only the heat. Steps of 2 µs over four hours are out of reach on any machine, since each waits for the one before.

## What was tried

Each on a real station, against the program of the first round.

| Route | On | Gain | Same answers? | Kept |
|---|---|---|---|---|
| Solve the heat on coarser copies of the box first (multigrid), and the cases side by side | `heat`, `heat-planted` | 8.5x | Yes, the files byte for byte | Yes |
| The proved check of the temperatures goes over the resistors once, not once for each point | `heat` | part of the 8.5x | Yes. What it promises is the same, and proved | Yes |
| The placer remembers what stands still and skips what is out of reach. The router keeps the list of barred cells. The spreading of heat checks only the new copper | `board` | 7.7x | Yes, the three files byte for byte | Yes |
| The firmware written out ahead of time as 301 functions of machine code | chip runs | 1.45x | Yes, each state of the chip | Yes |
| The chip runs ahead of the circuit until it needs a voltage | chip runs | 1.09x | Yes, after a fix (below) | Yes |
| The trip's first look, without the chip, runs only the islands that it uses. It also ran 8,000 other cases for each of its three searches and threw them away | `trip`, `trip-quick` | 1.23x, 1.05x | Yes | Yes |
| The 600 trials and the five-minute wait side by side | `firmware` | 4.4x on the clock, none in CPU | Yes | Yes |
| Keep the first look's answer on disk, since a change to the firmware doesn't touch it | `trip` | about 1.1 to 1.2x more, estimate | Yes | Not built. It's the next cheap step for a loop on the firmware |
| Eight runs in step in wide registers, the circuit and all | `trip-quick`, no chip | **0.8x, slower** | Yes | No. The compiler spills the registers to memory all the time. Tuned by hand 1.4x at best (estimate), and the chip can't join in |
| Stop a planted case at its first failed run | planted tests | almost nothing: the 15 long ones are the programs that pass | It would change the printed figures | No |
| Optimising by a recorded run (PGO) | all | not measured | | No. It needs another build of the compiler, 32 GB, and the disk had 3 to 5 GB free that morning |
| The whole program as one | chip runs | 1 % | Yes | No |
| The graphics card | chip runs | | | No, as in the first round |
| Fewer runs, longer steps, shorter runs after a trip, the trip without the chip | all | large | **No** | No |

## What this machine can't reach

**The trip on the chip, and `firmware_planted` with it, don't reach 5x here.** They are 1.4 to 1.6 and 1.3 times faster than this morning. Of the time that is left, a quarter is the circuit, a quarter the converters, timers and pins, and the rest the program and the going in and out of it. If each part were tuned by hand I'd expect 3x in all, not 5 (estimate).

What it would take, by estimate from the 9,923 CPU seconds of the full trip:

| Full trip in | Against 65 min | Threads with nothing else to do | Cost |
|---|---|---|---|
| 13 min | 5x | 13 | |
| 9 min | 7x | the 20 of this laptop, if nothing else ran on it | nothing |
| 6.5 min | 10x | 26 | |
| 3 to 4 min | 17 to 20x | 48, one rented server | about €1.40 to 1.60 an hour, or €320 to 850 a month |
| 1 to 2 min | 30 to 60x | 192, one rented machine | about US$10.35 an hour, so well under a dollar a trip. Spare capacity was listed at US$2 to 4 an hour |

`firmware_planted` is 36,923 CPU seconds, almost four full trips. On more cores its plan has to let more than two trips run at a time.

- **The cheapest step is the first one.** All morning 25 to 90 threads wanted this machine's 20, most of them for other sessions. The full trip above got 5 of the 20. A queue for the heavy runs, or the background work at the lowest priority, gives most of a 5x for nothing. That is David's call, since it slows the other work.
- The trip's runs don't wait for each other, but for the 8 rounds of its climb. So cores help almost in proportion.
- On another machine the bits have to be compared first: `trip-bits`, then the digest below.
- Prices are list prices found on 22 December 2026, not quotes, and the sources differ: [Vantage](https://instances.vantage.sh/aws/ec2/c8a.48xlarge?currency=USD) and [aws-pricing.com](https://aws-pricing.com/c8a.48xlarge.html) for the 192 cores (AWS c8a.48xlarge, US East), [WZ-IT](https://wz-it.com/en/blog/hetzner-cloud-vs-dedicated-server/) and [cloudtally](https://cloudtally.eu/hetzner-cloud-prices) for the 48 (Hetzner CCX63 and AX162). **Nothing was rented or bought.**

## How we know that the answers are the same

"Old" is the program before this round (f6741ae). For the whole stations it is 9caa927, before both rounds, whose files the first round had kept. "Final" is the proved build of the last commit that changes code, 21f189b.

- **The full trip.** All 23,232 runs on the final build, on the image of the committed result: `trip.json` and `worst-island.json` are the committed files, byte for byte, over 461 million ticks.
- **The short trip on the chip**, all 5,304 runs: the same words and files. On f27eb00, one commit before the final one.
- **Each state of the chip.** Over 192 runs, 2.9 billion instructions, the number that folds in every register and pin after each 2 µs is the old one.
- **Planted faults in the firmware.** `//firmware_planted` itself, all 54 programs, on the proved build of f27eb00: missed 2 of 42 faults, refused 4 of 12 sound changes, score 0.619. Those are the figures that `firmware_planted/README.md` records for this firmware, down to the ticks of 38.3, 37.2 and 36.4 µs. The kept `results/micro-inverter/firmware-planted.json` is from an older firmware and has other figures in a few lines. On five of the changed programs, the old program gives today's files byte for byte. And 16 trip runs on each of the 54 images, on the final build, behave as on the old program, chip states among them. The two that don't start fail with the same words.
- **Planted faults in the control.** `trip-planted`: the same 24 lines and the same file. 8 caught, 6 missed, 10 sound changes passed, as before. This ran on 1d0dc7d. The four code commits after it change nothing that this test runs.
- **Planted faults in the heat.** `heat-planted`, on f27eb00: the same 17 lines and score. All 10 faults caught, 1 of 7 sound changes refused, as before.
- **Planted faults in the proved code.** `//planted:proofs`, all 48 changes: 0 of 31 bugs missed, 2 of 13 harmless changes refused, score 0.846. Those are the counts of the record of 21 December. I compared the counts, not each line, since that record keeps no lines.
- **Whole stations on the final build**, words and files: `board` (files), `heat`, `firmware`, `schematic`, `factory`, `relay-quick`, `wave-quick`, `sun-quick`, `house-quick`, `jump-quick`, `trip-deep-short`, `trip-deep-motor-short`. On earlier builds of this round: `trip-quick` without the chip (files) and `trip-healthy-quick`.
- **Not run again:** the other three profiles, the whole `jump`, `house`, `sun`, `relay` and `wave` (their short forms ran), the other `trip-deep` stations, `circuit`, `//planted:control`, and the ngspice stations.

**Two mistakes of mine were found by these checks, and fixed.**

- With the planted fault "a task that turns interrupts off for 60 µs", two ticks follow each other without a gap. The run-ahead then gave the watch over the crossings a cleaner reading than the old program does. All the verdicts were the same, one digest wasn't. The first check, on the 15 programs that reach the trip, could not see it. So the rule is now: all 54.
- `tests/proof-faults.json` plants its faults by text that has to stand once in the code. The faster checks had doubled or removed the text of 7 of its 48. The code was reshaped, and the test file is as it was.

## Working with it

**A PASS of `trip-bits` is not enough after a change to `chip/` or `twin/src/rig.rs`.** It compares the short ways with the long way inside one program, and both can be wrong together. That happened once. The digests have to be the old program's too. For the base image (sha256 5f34ccc8…):

| Station | Digest | Chip's states |
|---|---|---|
| `trip-bits-few`, 16 runs | ce3858f84ad65562 | a79afb1b3b9454f0 |
| `trip-bits`, 192 runs | 3bfe67af8d39d18a | 148dfb0364de2851 |
| `trip-bits`, no chip | d8995a194eb6530f | |

`trip-pace` runs the same 192 without the comparison, for the clock.

**The written-out firmware, `chip/src/native.rs`, holds piece by piece.** Each of the 301 pieces carries a number for the instructions that it was made from. A program with a change keeps the pieces that the change left alone, and the rest runs one instruction at a time, as before. So a stale `native.rs` is slow and never wrong. `trip-bits` says how many hold: 284 on the image it was made from, 247 on the committed release, 1 for a program built at another level. To renew it after the firmware has changed much:

1. `twin DEVICE spell OUT FIRMWARE_DIR` writes `OUT/native.rs`.
2. Copy it to `chip/src/native.rs` and build again.
3. Compare the digests of the program before and after.

If the form of a piece changes, `native.rs` has to be emptied first, or the twin that writes the new one doesn't build.

## Choices made in this round

- **Both readings of "hour-long"**: on the clock, and inside the simulation. The brief's word "film" may be "thermal". `film/` has no such test.
- **Stopped the chip runs there.** What is left is many small parts, and cores give more for less work.
- **Pieces hold by their instructions, not by the image.** The first form held for one image only, so any change to the firmware lost all of the gain. That is just when somebody waits.
- **17 pieces that begin inside a block of conditions are refused**, always. They cost nothing measurable.
- **While the heat is being spread, a board is checked for its new copper only.** The finished board still goes through the whole proved check. The three files are the same bytes.
- **`heat.cir` for ngspice differs in about the 13th digit** at 8 of its feeds. The solver ends in another last bit there. The judged temperatures in `heat.json` are the same bytes.
- **All of the machine's threads in place of 16.**
- **The full run and its plan stay as they are.** `//fullrun` still doesn't use the kept answers.

## Found on the way

- **`heat-planted` refuses one of its 7 sound changes and exits 1**: "the diode D4 loses three times as much: U2 gets to 110.5 degC inside, over its 110". The old program, let run to its end for the first time (46 minutes), says the same. Either the change is not a sound one or U2 has too little margin.
- **The first commit of this round, 0a4ada8, says that the chip runs ahead. It never did**, by a mistake of mine. 44a7ab6 is the first where it does.

# The first round

What follows is the record of the night before, as it was written then.

Measured for the brief "make the simulations 10x, then 100x faster", on the branch `sim-speed`, which starts at 9caa927.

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

**On a shared machine, the full trip goes first.** On the laptop where this is made, the work of other Claude sessions runs at the lowest priority while a full trip runs, and goes back to normal when it ends. In its first minutes, at a load of 180, that took a trip from about 2 threads to about 6. So a time measured there during somebody else's trip says nothing. PLUGS's repository holds it, in `bench/testwatch/` (`README.md`, "A full trip goes first").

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
