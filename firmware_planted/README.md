# firmware_planted

tests/firmware.py in Rattle: plants faults in the firmware, one at a time, and looks whether the stations refuse them.
tests/firmware.py was retired on 21 December 2026, once this had matched it with the real stations (below); its last
version is in git's history.

    bazel-bin/firmware_planted/firmware_planted TWIN CORTEXCHECK OUT [PART OF A NAME]

Each case changes the program's source, how it is built, the device it is built for, or the board the stations run it
on. The changed program is built for the chip in this program (//firmware_build) and runs on two models of the chip:
for two seconds on the crate cortex (//cortexcheck), and in the firmware station on `chip/`. Then the quick trip runs if
neither found anything. Ten builds and first stations run
at once, and two trips, as the Python's two thread pools. It prints a line for each case, in order, writes
OUT/firmware-planted.json and prints the score. The twin is started through //run.

## Where the facts are

tests/firmware-faults.json holds the 42 faults and 12 sound changes (name, faulty, edits, level, device, board), the
design and where it is composed, the source folder, the name that marks a settings edit, the default level, the two
stations in order and how many of each run at once. tests/firmware.py read them too; its cases were equal to its old
literals (checked in Python before they were deleted).

A case's `device` and `board` edits change the composed device, `out/composed/micro-inverter.json`: the design with the
limits of `requirements/limits/micro-inverter.json` beside it, written as Python's `json.dumps(indent=2)` writes it. So a
figure that the device file holds on one line, `"watchdog": ["32 steps", "E", "…"]`, stands there over four, and an edit
names its key, a new line, six spaces and its value: `"watchdog": [\n      "32 steps"`.

## Tactical calls

- **Every program starts on the crate cortex too** (21 December 2026). `chip/` counts each instruction at its slowest, so
  it can't see a wait that is too short: it passed a program that switched a converter on 7 clocks after its
  calibration, where ST asks 16. The crate cortex gives each instruction the clocks that Arm gives and refuses it. The
  start takes two seconds beside the firmware station's two minutes. The firmware station still runs when the start
  fails, so that what it catches by itself stays known. A case that both refuse says both.
- **The build runs in this program**, so a refused build's reason comes from the build's message, as build.py would
  write it to standard error.
- **The counts are //spoil/core's tally**, whose counts are proved there; one proved tally serves both ports.
- **A wait looks again every fifth of a second.** The dialect's `Condvar` asks for a promise with a level; a case takes
  minutes, so polling costs nothing.
- **`ensure_ascii=False`**: pyjson writes `ensure_ascii=True`, so `unescaped` turns each `\uXXXX` of a character from
  U+007F on back into the character, as Python writes it. Tested against Python.
- **A device or board edit names the figure as the composed device writes it** (21 December 2026), not by its path in
  the device file. The cases stay edits of text, the program stays as it was shown equal to the Python, and a figure
  that moves still stops the program at its case, as these did.
- **The control's wait is cut in the device file**, `control.wait`, and not in `settings.rs` (21 December 2026). The
  twin writes the settings from the device file: the wait stands twice in `settings.rs`, in `PROFILES` (BC Hydro's, the
  first) and in `SETTINGS`, and the program takes its limits from `PROFILES` once the link at J3 has picked one. So
  `SETTINGS` alone changes nothing that it does. The code beside the chip gets the same count, so only the station's
  rule can refuse it, against the limits file's `wait` of 300 s, which the case leaves as it is. The other three
  profiles keep their own waits; the stations run BC Hydro's.
- **An unlocked chip is taken like a locked one at `let lock = locked();`** (21 December 2026). Since the profile is
  kept in the one-time area (1eee621), two places read the lock: the choice of a profile and the hold for an unlocked
  chip. The old edit, `if !locked() {` to `if false {`, stood where the second now reads `if !lock {`; changed there
  alone, an unlocked chip still gets no profile and never feeds, so it is not taken like a locked one.

## What is proved, and what is only checked

- Proved (in //spoil/core): the four counts, faulty plus sound is all the cases, missed ≤ faulty, alarms ≤ sound.
- Checked: `bazel test //firmware_planted/core:all` against tests/firmware.py's own functions (the record and the last
  line, a station's words, a refused build, `ensure_ascii=False`).
- Checked against the Python with a stand-in twin (`firmware-settings` is the real twin's; the firmware station and
  the trip answer from the sha256 of the firmware.bin they are given, so equal answers need equal builds) and the real
  rustc, on three filters (`watchdog`: 5 cases, among them a device edit that no longer fits and stops both;
  `minute`: a settings edit; `built for size`: level s): the same lines, the same standard error, the same
  firmware-planted.json and the same commands. A build at level s holds its source's path, so the two are equal byte
  for byte when they build in the same folder, as they did.

- Checked against the Python with the real twin and stations, on 21 December 2026, on the tree of that day's full run
  (a6bcdcf), one filter after another: `crystal`, `half a second`, `wait cut` and `built at level 1`. The same lines,
  the same standard error and exit status, and the same files, byte for byte (28, 3, 15 and 26 files). The sound build at
  level 1 went through the firmware station and the quick trip in both, and passed.

## The cases on 21 December 2026

Nine cases no longer planted. The seven device and board edits named a figure on one line, as the device file holds
it, and the composed device writes it over four. "the control's wait cut to a minute" changed `wait: 36660,` in
`settings.rs`, which now stands there twice, so the build refused it and it counted as caught without a station. "an
unlocked chip is taken like a locked one" changed `if !locked() {`, which has been `let lock = locked();` and
`if !lock {` since 1eee621. Each stopped the program at its turn, or was refused by the build. They are planted again
(afd7962), as "Tactical calls" says.

On this branch, whose firmware, twin and device are those of 0ef5dda, each of the 53 cases plants, each text standing
once, and each build goes through: `//firmware_build:build` built every changed program at its level. The three board
cases build the unchanged image (sha256 54710bb0…), as they should; every other case changes it. Then each case ran
once through `//firmware_planted`, with the real twin and rustc, never more than two twins at a time: the first 12 in
one run of the whole file with one worker for each station, stopped there because the machine stood at a load of 70
to 93 on its 20 cores and a case took 10 to 30 minutes; the other 41 one name to a run, at most two runs at once. Missed 2 of
41 planted faults, refused 3 of 12 sound changes, score 0.701, where the run kept before it
(`results/micro-inverter/firmware-planted.json`, an older tree) missed 2 of 39 and refused 1 of 12, 0.865. The two
faults missed are the two of the kept run. Of the three sound changes refused, one was refused there too.

| Case | Faulty | What it changes | Its line on 21 December 2026 |
|---|---|---|---|
| built without any optimisation | yes | level 0 | firmware: 4 ticks began before the last was done |
| the kernel's timer started with its count not cleared | yes | `kernel.rs` | firmware: twin: the device file asks for profile 0 and the program keeps 255 |
| a task started from its address with the lowest bit set | yes | `kernel.rs` | firmware: misuse: an exception returns to 0x08000401, an address with its lowest bit set |
| the clock stays at 16 MHz | yes | `main.rs` | firmware: twin: the firmware doesn't start: |
| three waits too few for the flash | yes | `main.rs` | firmware: misuse: the flash is read with 1 waits at 170 MHz, which is too fast for it |
| the converter at twice the clock that it bears | yes | `main.rs` | firmware: misuse: the converter's clock is 170 MHz, and 52 is the most |
| no time for the converter to sample | yes | device: `chip.sampling` 95 half-cycles to 5 half-cycles | **passed (WRONG)** |
| the converter not calibrated | yes | `main.rs` | firmware: misuse: converter 2 isn't calibrated |
| the two voltages of the wires swapped | yes | `main.rs` | trip-quick: 305 of 5304 islands lived longer than the rule allows |
| both switches at the panel on together | yes | `main.rs` | firmware: the second switch follows the first by 0.994 of a period, and not by half |
| the second timer never started | yes | `main.rs` | firmware: the second switch follows the first by 0 of a period, and not by half |
| a port used before its clock is on | yes | `main.rs` | firmware: misuse: the firmware uses the part at 0x48000418 before its clock is on |
| the wrong way round in the bridge | yes | `main.rs` | firmware: 1 of 6115663 ticks on the chip gave other orders than the proved code beside it |
| a leg’s old switch left on as the new one comes | yes | `main.rs` | **passed (WRONG)** |
| the drivers stay on after a trip | yes | `main.rs` | firmware: the drivers are still off after 309 s of good mains |
| a relay that the program never releases | yes | `main.rs` | firmware: the drivers are still off after 309 s of good mains |
| a crash that leaves the relays closed | yes | `main.rs` | firmware: the crystal stops, and the relays stay closed for 4.33 ms after the drivers are off |
| the two relays swapped | yes | `main.rs` | firmware: 2802 of 6115663 ticks on the chip gave other orders than the proved code beside it |
| the link read in the place of the panel | yes | `main.rs` | firmware: the drivers are still off after 309 s of good mains |
| no watchdog | yes | `main.rs` | firmware: the program hangs, and the drivers stay on |
| a watchdog of half a second | yes | device: `chip.watchdog` 32 steps to 4000 steps | firmware: the program hangs, and the drivers are off only after 542.4 ms, where the design allows 10 ms |
| nobody watches the crystal | yes | `main.rs` | firmware: the crystal stops, and a switch at the panel stays on for 4331.8 us, where the transformer bears 7.8 us |
| a crash that leaves the drivers on | yes | `main.rs` | firmware: the crystal stops, and a switch at the panel stays on for 43 us, where the transformer bears 7.8 us |
| the watchdog fed while the control stands still | yes | `main.rs`, `registers.rs` | firmware: the drivers are still off after 309 s of good mains |
| the thermistor not looked at | yes | `main.rs` | firmware: the thermistor says 5 % over the limit, and the drivers stay on |
| a thermistor that comes off not noticed | yes | `main.rs` | firmware: the thermistor comes off, and the drivers stay on |
| an unlocked chip is taken like a locked one | yes | `main.rs` | firmware: a chip as it is sold feeds the wires |
| only the debug port is looked at, and not where the chip starts | yes | `main.rs` | firmware: a chip that starts where a pin says feeds the wires |
| a debug port that is half shut counts as shut | yes | `main.rs` | firmware: a chip with its debug port half shut feeds the wires |
| the memory protection never turned on | yes | `main.rs` | firmware: something else in the program writes over a limit, and the drivers stay on |
| the lamp winks once too few | yes | `main.rs` | firmware: the lamp gives 9 flashes and not 10: at full power, a wink for each tenth |
| the lamp gives heat the number of a damaged program | yes | `main.rs` | firmware: the lamp gives 6 flashes and not 5: too hot |
| the program not read over | yes | `main.rs` | firmware: a bit of the flash flips, and the drivers stay on |
| the kernel’s beat above the control interrupt | yes | `kernel.rs`, `main.rs` | firmware: 78 ticks began before the last was done |
| a task that turns interrupts off for 60 us | yes | `main.rs` | firmware: 52 ticks began before the last was done |
| stacks of 24 words | yes | `kernel.rs` | firmware: the stack of task 1 is used up to 80 of 96 bytes |
| the control’s wait cut to a minute | yes | device: `control.wait` 36660 readings to 7332 readings | firmware: the drivers came on after 61.4 s of good mains, and the rule asks for 300 s |
| the readings’ noise cleaned by a filter of 64 ticks | yes | `main.rs` | firmware: the drivers are still off after 309 s of good mains |
| the current read without its amplifier | yes | `main.rs` | firmware: misuse: the converter reads the amplifier, which isn't on and joined to it |
| the ticks at 100 us, with the numbers for 50 | yes | `main.rs` | firmware: the drivers are still off after 309 s of good mains |
| a crystal of 8.4 MHz in the place of 8 MHz | yes | board: `chip.crystal` 8 MHz to 8.4 MHz | firmware: misuse: the clock is 178 MHz, and 170 is the most |
| built for size | no | level s | **trip-quick: a tick took 38.5 us, and the design allows 35 us (WRONG)** |
| built at the highest level | no | level 3 | passed |
| built at level 1 | no | level 1 | passed |
| a watchdog one beat longer | no | device: `chip.watchdog` 32 steps to 33 steps | passed |
| the watchdog’s clock at its fastest | no | board: `chip.slow_clock` 29.5 kHz to 34 kHz | passed |
| a crystal that starts in 5 ms | no | board: `chip.crystal_starts` 2 ms to 5 ms | passed |
| the converter samples twice as long | no | device: `chip.sampling` 95 half-cycles to 185 half-cycles | **trip-quick: a tick took 37.2 us, and the design allows 35 us (WRONG)** |
| the lamp blinks at another rate | no | `main.rs` | passed |
| the program read over twice as fast | no | `main.rs` | passed |
| one wait more for the flash | no | `main.rs` | **trip-quick: a tick took 36.5 us, and the design allows 35 us (WRONG)** |
| the two timers start in the other order | no | `main.rs` | passed |
| the heat looked at by ten readings | no | `main.rs` | passed |

## The 54 cases with our own chip core beside the old model, 22 December 2026

The planted run now starts each changed program on the crate `cortex` too, for 2 s, and has a 54th case: a wait that the
compiler may shorten, before a converter is turned on. All 54 ran in one go on `converter-wait`, with the wait that can't
be shortened in the program. **48 of 54 are right.** It missed 2 of 42 planted faults and refused 4 of 12 sound changes:
score 0.619.

- **The new case is caught, and only by the new core**: "a store of 0x10000001 to 0x50000108", the converter turned on
  before ST's wait is over. The older model passes it, for it counts each instruction at its slowest.
- **The two faults missed are the same two** (GAPS 36), and the new core misses them too.
- **Three of the sound changes refused are the same three** (GAPS 14): 38.3, 37.2 and 36.4 us against the 35 allowed.
- **The fourth is new, and is the station's own false alarm**: "a crystal that starts in 5 ms" gives 39,881 control ticks
  in 2 s. `stations/firmware-on-cortex.json` allows 100 ticks fewer than 40,000 for the start, which is 5 ms, and here the
  crystal alone takes that. The program is sound. The limit was written before the first run and stays as it is. The
  count should begin at the first tick and not at the reset, which is another measure and needs its own planted case.

## The full trip with the longer wait, 22 December 2026

The trip station ran whole (`trip`, 15,232 islands) on the program with the mended wait. It passes, as before: no island and no
bad mains missed, the longest island 76.9 ms (78.4 in the kept run) against the 160 allowed, 0 of 461 million ticks unlike the
proved code. The quick trip passes under each of the four utilities' settings.

One figure moved: healthy mains with notches and ringing cut the inverter off 7 times in 1,000, and 3 times in the kept run. So
the same station ran on the old program and on two copies whose wait is longer still, with everything else the same:

| Program | Cut off, of 1,000 with notches and ringing | Longest island | Longest tick |
|---|---|---|---|
| Before, the wait shortened by the compiler | 3 | 78.4 ms | 33.18 us |
| The mended wait, 16 cycles named | 7 | 76.9 ms | 32.98 us |
| 40 cycles named | 6 | 80.7 ms | 33.19 us |
| 100 cycles named | 4 | 76.4 ms | 33.35 us |

The old program gives the kept run again, figure for figure. The count moves with the moment at which the program starts, by a
fraction of a microsecond, and doesn't grow with the wait. So the kept 3 is one draw of a figure near 5. Four runs can't rule out
that the old program was a little better. All are far under our own limit, 0.5 % of the 5,000 healthy runs (`nuisance`).

## Not done yet

- **The new core's tick count begins at the reset**, so it refuses a sound program whose crystal starts slowly (above).

- **Two faults get past both stations** (GAPS 36), as in the kept run. "no time for the converter to sample": with
  the shortest sampling time, 2.5 of the converter's cycles, the firmware station passes (its longest tick 22.64 us)
  and so does the quick trip (the longest of 5,304 islands 77.6 ms). The chip's model charges its 5 pF from the pin,
  where 1 nF feeds it, so it sees no harm. A maker's datasheet sets the most resistance of the source for each
  sampling time; the model holds no such rule, and we haven't read ST's figures for it. "a leg's old switch left on as
  the new one comes" swaps two lines of `apply`, but the bridge rests round each crossing (`wave.rt`), so the old
  switch is already off when the new one comes, and no station can see the order.
- **Three sound changes go over the tick in the quick trip** (GAPS 14): the program built for size, 38.5 us (35.1 in
  the run kept before), the converter sampling twice as long, 37.2 us (it passed in the run kept before), and one wait
  more for the flash, 36.5 us, where the design allows 35. The kept run of the merged tree, below, read 38.1, 37.3 and
  36.5 us. The firmware station passes all three: its longest tick for the first
  two is 32.01 and 31.02 us. The program has grown into its tick, so a change that costs a little time no longer fits.
  Whether these are still sound changes, or the tick's 35 us (`chip.busy`, 70 %) is the figure to look at, is a call
  for whoever owns the design; the cases and the limit stay as they are.
- **The device and board edits hold the composed device's layout.** A change to how the composer writes, or a figure
  that moves, stops the program at the case. That is loud, as it should be. A case could instead name its figure by
  its path (`chip.watchdog`) and a new value, and the program change the value in the parsed device.
- **The run of the whole file at its own 10 and 2 workers** was made on 21 December, once this branch was merged into
  whole-bench (4974a14): `firmware_planted TWIN OUT`, all 53 in one run, 68 minutes. It is the kept run now,
  `results/micro-inverter/firmware-planted.json`: missed 2 of 41 planted faults, the same two, and refused 3 of 12
  sound changes, the same three, at 38.1, 37.3 and 36.5 us; score 0.701.
