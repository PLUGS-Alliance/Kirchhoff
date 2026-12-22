# firmware_planted

tests/firmware.py in Rattle: plants faults in the firmware, one at a time, and looks whether the stations refuse them.
tests/firmware.py was retired on 21 December 2026, once this had matched it with the real stations (below); its last
version is in git's history.

    bazel-bin/firmware_planted/firmware_planted TWIN OUT [PART OF A NAME]

Each case changes the program's source, how it is built, the device it is built for, or the board the stations run it
on. The changed program is built for the chip in this program (//firmware_build) and runs on the chip's model: the
firmware station first, then the quick trip if the firmware station finds nothing. Ten builds and first stations run
at once, and two trips, as the Python's two thread pools. It prints a line for each case, in order, writes
OUT/firmware-planted.json and prints the score. The twin is started through //run.

## Where the facts are

tests/firmware-faults.json holds the 41 faults and 12 sound changes (name, faulty, edits, level, device, board), the
design and where it is composed, the source folder, the name that marks a settings edit, the default level, the two
stations in order and how many of each run at once. tests/firmware.py read them too; its cases were equal to its old
literals (checked in Python before they were deleted).

## Tactical calls

- **The build runs in this program**, so a refused build's reason comes from the build's message, as build.py would
  write it to standard error.
- **The counts are //spoil/core's tally**, whose counts are proved there; one proved tally serves both ports.
- **A wait looks again every fifth of a second.** The dialect's `Condvar` asks for a promise with a level; a case takes
  minutes, so polling costs nothing.
- **`ensure_ascii=False`**: pyjson writes `ensure_ascii=True`, so `unescaped` turns each `\uXXXX` of a character from
  U+007F on back into the character, as Python writes it. Tested against Python.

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

## Not done yet

- Three cases no longer fit today's device, and stop the program at their turn, as they stopped tests/firmware.py:
  "a watchdog of half a second" (`"watchdog": ["32 steps"` is not in the composed device), "a crystal of 8.4 MHz in
  the place of 8 MHz" (`"crystal": ["8 MHz"` is not in the board), and "the control's wait cut to a minute", whose
  text in `settings.rs`, `wait: 36660,`, is not there, so the build refuses it and it counts as caught without a
  station. That is a fault of the cases, not of the port.
