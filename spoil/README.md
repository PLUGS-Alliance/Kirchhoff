# spoil

tests/stations.py in Rattle. It spoils the micro-inverter one thing at a time and checks whether the stations notice.
tests/stations.py was retired on 21 December 2026, once this had matched it on a full run (below); its last version is
in git's history.

    bazel build //spoil:spoil
    bazel-bin/spoil/spoil TWIN schematic|board|circuit|devices [OUT]

The command line is the same as Python's. TWIN is the built twin, and OUT is the folder its stations wrote to (default:
`out`). Each case is faulty or sound. A faulty case that passes is a miss. A sound case that is refused is a false
alarm. The score is 1, less the share of misses, less the share of false alarms, and never below 0. The exit code is 1
if a faulty case was missed.

| Group | What it spoils | What it runs |
|---|---|---|
| schematic | the device file | the schematic check |
| board | the released board's edits (board.jsonl) | the proved crate's judge of the board |
| circuit | the columns of ngspice's binary answers, in place, put back after each case | the circuit check |
| devices | the device file | the decks, then ngspice through //fullrun's `spice`, then the circuit check |

Run it from inside the repository: it finds the top of the repository through `spec_pinned::root()` (`KIRCHHOFF_ROOT`,
`BUILD_WORKSPACE_DIRECTORY`, or the working folder upward).

## The parts

- **spoil/core** (`//spoil/core:spoil_core`). Pure: it reads no file and starts no program.
  - `device.rs`: the edits of a device file.
  - `board.rs`: the board's line picks and edits, with Python's arithmetic. A whole number stays whole, and
    `round(x, 6)` is CPython's.
  - `raw.rs`: the header of ngspice's binary answer, and the column changes.
  - `report.rs`: what the twin's words come to, and the lines that the group prints.
  - `tally.rt`: the tally, proved.
- **spoil** (`//spoil:spoil`, `proved = False`). The adapter: the command line and the files.
  - It starts the twin through //run, which calls the C library, so it can't be proved.
  - It runs ngspice through //fullrun's `spice`, as tests/stations.py ran tests/spice.py.
  - It reads and writes the binary answers in place, in blocks of 4 MiB.
- **spoil/core/src/golden.rs**. Python's own answers on small inputs, kept as data: see "Where the goldens came from".

## The facts moved to tests/spoiled.json

tests/stations.py held its cases as code: lambdas and numpy expressions. They are now data in tests/spoiled.json, in a
small vocabulary. Both programs read it until the Python went. tests/stations.py interpreted it, and its outputs stayed
the same (checked below).

- **Shared:**
  - the design, `devices/micro-inverter.json`;
  - the folder of a spoiled copy, `spoiled`;
  - the firmware folder, `firmware`.
- **schematic:** the station `schematic`, and 20 cases. Each case has a title, `faulty`, and edits of the device file:
  - `{"set": PATH, "to": FIELDS}`: Python's `dict.update` at PATH. A field that is there keeps its place. A new field
    goes at the end.
  - `{"set_where": PATH, "field": F, "is": V, "to": FIELDS}`: the same update, on each item of a list whose field F
    is V.
  - `{"reverse": PATH}`: the object's fields in reverse order.
- **board:**
  - the station `board-judge`, and the file `board.jsonl`;
  - the copper tools (`add_plate`, `add_track`, `add_via`), and the tools of a track, a plate and a placed part;
  - what makes a track straight: width 0.25 and longer than 8;
  - 18 cases.
  - A case picks one line by one of these selectors:
    - `{"part": NAME}`;
    - `{"straight": "first" | "longest"}`;
    - `{"net": NET, "tool": TOOL, "which": "first" | "longest"}`.
  - Then it uses one of these edits on that line: `drop`, `shorten` (`by`), `move` (`by`), `move_to` (`at`, `fields`),
    `halve`, `split`, `copy`.
  - Or it uses one of these edits on the whole board: `add`, `reverse_copper`, `drop_last`. A figure of `add` is a
    number, or `{"of": SELECTOR, "take": FIELD, "plus": N}`. A minus is a negative `plus`.
- **circuit:**
  - the station `circuit-short`, the folder `circuit`, the seed 7, and the time column `time`;
  - what a current is: a name that starts with `i(` or holds `#branch`, read on every 97th row;
  - where the switch opens: word 5 of the `Vopen` line of `island.cir`;
  - 12 cases. Each case names a file, and a column or `{"largest_current": FILE}`. The title can hold `{column}`.
  - The changes: `scale`, `add`, `roll`, `zero_every`, `nan_at_middle`, `zero_after_open`, `noise_times`,
    `noise_plus`.
- **devices:** the decks station `circuit-decks-short`, the station `circuit-short`, the island file
  `worst-island.json`, and 10 cases with the same edits as schematic.

## Tactical calls

- **The noise is not numpy's.**
  - Python draws with `numpy.random.default_rng(7).standard_normal`. Rattle can't match that stream.
  - spoil draws with `draw::Xoshiro::new(7)`: one normal per row, and one generator for all the cases, in order, as
    numpy's is.
  - Effect: the three noise cases (a millionth of a current, a microvolt, a millionth of the fuse current) write
    other values than Python. The verdicts should be the same: the noise is a millionth of the signal, and a check
    that refuses it is wrong either way.
  - Making the noise equal would have meant changing tests/stations.py to draw with stages/draw.py. That change was
    not made: it changed Python's outputs. Both are retired now.
- **The columns are changed in place, in blocks.**
  - Python's `numpy.memmap` writes the column into the file, flushes it, runs the twin, then writes the kept column
    back.
  - spoil does the same with positional reads and writes (`FileExt::read_exact_at` and `write_all_at`), 4 MiB of rows
    at a time. It does not load a whole answer: the real ones are large.
- **A path is resolved with one leading slash.**
  - `pypath::resolve` gave `//tmp/...` for an absolute path when this crate was written. spoil takes one slash off
    TWIN and OUT, because the twin is given these words.
  - pypath's `join` now gives one slash, as pathlib does (commit 9a63562), so that step no longer changes a path. It
    stays as a guard.
- **Errors end like Python's.** Where Python stops with a traceback, spoil writes the exception's last line to
  stderr and exits with 1, which is Python's code for an uncaught exception. This includes:
  - the assertion that the twin ended with 0, 1 or 2;
  - a `KeyError`;
  - ngspice failing to answer a deck (Python's `check=True`).
- **Python's numbers on the board.**
  - Sums of two whole numbers stay whole. `round` of a whole number is that number.
  - `/ 2` is a float, and `max` keeps the first of the largest.
  - A whole number and a float are compared as floats. Python compares them exactly. The two differ only beyond 2^53,
    which no coordinate reaches.
- **Column names follow Python's dict.** A repeated name means its last column, and the currents count each name once.
  The real answers repeat no name.
- **The composed device.** `firmware_build::composed` writes `out/composed/`, as bench/spec.py's `composed_path` did.
  The twin reads its limits from that file.
- **Small goldens.**
  - golden.rs holds the SHA-256 of each spoiled file, not the file, and small inputs made from the real ones:
    - the parts and types that the edits name;
    - the board lines that the cases pick, with the lines beside them;
    - two small answers of ngspice whose numbers are exact in binary.
  - This keeps each string under 30 kB.
  - spoil/make_goldens.py wrote these answers with tests/stations.py's own functions, with a stand-in in the twin's
    place (below).

## Where the goldens came from

`core/src/golden.rs` was written by `spoil/make_goldens.py`, a Python script, at 5fc5f8e. It ran tests/stations.py's own
functions under CPython 3.11.3 and numpy 2.4.1, on small inputs made from the real ones, with a stand-in in the twin's
place. It read tests/spoiled.json, the design and `results/micro-inverter/board.jsonl`.

On 21 December 2026, at 73563f0, it was run once more, and it wrote golden.rs byte for byte as committed (SHA-256
`b99e1161c2e58dbdca8ce701e9f218d1a87136e29e48221045c295d7cffd5e11`). Then it was deleted, with the stand-in check below,
when the Python of the goldens and trials was retired (`BENCH-IN-RATTLE.md`).

The goldens now stand as data, like any golden file: nothing makes them again. golden.rs keeps the header that
make_goldens.py wrote, so its bytes are still the Python's. To change a golden, change golden.rs by hand, and say why in
the commit.

golden.rs holds its own copy of tests/spoiled.json, `SPOILED`, as it was on that day: the cases that its answers are for.
The tests read that copy. `//spoil:spoil` reads tests/spoiled.json itself, so a case added there or changed is run by spoil
and tried by no golden, until one is written for it by hand.

## Proved, and only checked

**Proved** (`src/tally.rt`, by the build). For any list of cases, the tally gives:

- each of the four counts (faulty, sound, missed, false alarms) as its specification in `specs/Lib.antt` defines it;
- faulty + sound = the number of cases;
- missed ≤ faulty;
- false alarms ≤ sound;
- no overflow.

A tally broken on purpose (a miss counted when the case was refused) is refused by the prover. This was tried once.

**Checked by tests** (`bazel test //spoil/core:spoil_core_test`, 8 tests, against Python's own answers):

- each spoiled device file of schematic and devices: 30 cases, byte for byte;
- each spoiled board: 18 cases, byte for byte;
- each spoiled answer of ngspice that has no noise: 9 cases, both files, byte for byte;
- the titles, including the largest current that `{column}` names;
- what `twin` makes of 9 sets of words, including a code of 3, which Python refuses with an assertion;
- the tally's lines, including the score's rounding and its floor of 0;
- the score formula is a float and is only checked, not proved.

**Checked with stand-ins, until 21 December 2026.** `spoil/check/run.sh WORK REAL_OUT` ran no twin and no docker. It
ran each group in Python (tests/stations.py) and in Rattle, on fresh copies of one fixture, and `compare.py` held the two
side by side. `make_fixture.py` made the fixture:

- the real board.jsonl;
- a worst island;
- ngspice answers with the real headers and made-up rows;
- the stand-in `twin`, which logged its words and the SHA-256 of the device file and of its input, and answered by a
  fixed rule;
- the stand-in `docker`, which logged its words and the deck.

Its last run was on 21 December 2026, at 73563f0, with the fixture made from a run of the twin on 19 December, whose
answers have 155 and 70 columns (the first run's had 182 and 88). What compare.py found:

| Group | Calls | Printed lines and exit code | Each call's words and the SHA-256 of each spoiled file |
|---|---|---|---|
| schematic | 20 | the same | the same |
| board | 18 | the same | the same |
| circuit | 12 | the same | the same, except the 3 noise cases |
| devices | 22 (6 are docker) | the same | the same |

Both programs also left the answers of ngspice as they were, and no spoiled folder, and neither wrote to stderr. The
verdicts with the stand-ins, the same in both:

| Group | Missed | False alarms | Score | Exit |
|---|---|---|---|---|
| schematic | 6 of 14 | 5 of 6 | 0.000 | 1 |
| board | 8 of 12 | 3 of 6 | 0.000 | 1 |
| circuit | 0 of 8 | 0 of 4 | 1.000 | 0 |
| devices | 2 of 6 | 1 of 4 | 0.417 | 1 |

These are the stand-in's rule, not the twin's. The rule reads the hash of what the stand-in is given, so the verdicts
and the number of docker calls are not those of the first run, when the device file was another.

Then the check was deleted with make_goldens.py: `run.sh`, `make_fixture.py`, `compare.py`, and the stand-in `twin` and
`docker`, which were Python scripts too. It held spoil to tests/stations.py, so it can't run without the Python.

tests/stations.py itself was checked the same way before and after its cases moved to tests/spoiled.json. On all four
groups, the stdout, the logs and the stderr were the same, and the stderr was empty.

## Against the real twin, 21 December 2026

Before tests/stations.py went, each group ran in both languages on its own copy of that day's full run (a6bcdcf, made by
`//fullrun:carry`), with the real twin and the real Docker, one after the other. The copies left out ngspice's answers,
but the circuit group's, which spoils those of `circuit/` in place.

| Group | Python | Rattle | Printed lines and exit | Files left in the copy |
|---|---|---|---|---|
| schematic | 0.6 s | 0.2 s | the same 21 lines, exit 1: missed 1 of 14 ("the output diode the wrong way round", which the devices group names as a miss of the schematic check) | the same |
| board | 5.9 s | 12.4 s | the same 19 lines, exit 0 | the same |
| circuit | 2 min 36 s | 5 min 8 s | the same 13 lines but the copy's folder in one, exit 0 | the same |
| devices | 22 min 50 s | 23 min 49 s | the same 11 lines, exit 0 | the same |

Neither wrote to stderr. The noise cases' verdicts were the same in both, though their values differ (above).

## Not done

- The noise cases' values differ from Python's (above).
- The score formula is not proved: it is a float.
- A traceback's text is not reproduced, only its last line and the code 1.
- The tracebacks of Python's own errors in a malformed tests/spoiled.json may name other keys first. spoil reads some
  fields in another order.
- Nothing checks the adapter (`src/main.rs`: the command line, the words given to the twin and to docker, the files
  in place) since the stand-in check was deleted. The tests check the core, against the goldens.
- A new case in tests/spoiled.json has no golden (above).
