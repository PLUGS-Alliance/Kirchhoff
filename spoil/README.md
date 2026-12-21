# spoil

tests/stations.py in Rattle. It spoils the micro-inverter one thing at a time and checks whether the stations notice.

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
  - It runs ngspice through //fullrun's `spice`, as tests/spice.py does.
  - It reads and writes the binary answers in place, in blocks of 4 MiB.
- **spoil/make_goldens.py**. It writes `core/src/golden.rs`, which holds Python's own answers on small inputs.
- **spoil/check/**. The stand-in check: `run.sh`, a stand-in `twin` and `docker`, `make_fixture.py` and `compare.py`.

## The facts moved to tests/spoiled.json

tests/stations.py held its cases as code: lambdas and numpy expressions. They are now data in tests/spoiled.json, in a
small vocabulary. Both programs read it. tests/stations.py interprets it, and its outputs stayed the same (checked
below).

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
  - To make the noise equal, change tests/stations.py to draw with stages/draw.py, the Python twin of //draw. That
    change was not made here: it changes Python's outputs.
- **The columns are changed in place, in blocks.**
  - Python's `numpy.memmap` writes the column into the file, flushes it, runs the twin, then writes the kept column
    back.
  - spoil does the same with positional reads and writes (`FileExt::read_exact_at` and `write_all_at`), 4 MiB of rows
    at a time. It does not load a whole answer: the real ones are large.
- **A path is resolved with one leading slash.**
  - `pypath::resolve` gives `//tmp/...` for an absolute path. It joins each part to `/`, and two leading slashes are
    kept.
  - spoil takes one slash off TWIN and OUT, because the twin is given these words.
  - //fullrun's `spice` also uses `pypath::resolve`, so docker gets `-v //tmp/...:/work`. Linux reads that as the same
    folder. It is not fixed here: fullrun and pypath are not this crate's. The fix belongs in `pypath::resolve`.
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
- **The composed device.** `firmware_build::composed` writes `out/composed/`, as bench/spec.py's `composed_path` does.
  The twin reads its limits from that file.
- **Small goldens.**
  - golden.rs holds the SHA-256 of each spoiled file, not the file, and small inputs made from the real ones:
    - the parts and types that the edits name;
    - the board lines that the cases pick, with the lines beside them;
    - two small answers of ngspice whose numbers are exact in binary.
  - This keeps each string under 30 kB.
  - make_goldens.py writes these answers with tests/stations.py's own functions, with a stand-in in the twin's place.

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

**Checked with stand-ins** (`spoil/check/run.sh WORK REAL_OUT`). It runs no twin and no docker. Each group runs in
Python and in Rattle, on fresh copies of one fixture:

- the real board.jsonl;
- a worst island;
- ngspice answers with the real headers (182 and 88 columns) and made-up rows;
- the stand-in `twin`, which logs its words and the SHA-256 of the device file and of its input, and answers by a
  fixed rule;
- the stand-in `docker`, which logs its words and the deck.

What compare.py found:

| Group | Calls | Printed lines and exit code | Each call's words and the SHA-256 of each spoiled file |
|---|---|---|---|
| schematic | 20 | the same | the same |
| board | 18 | the same | the same |
| circuit | 12 | the same | the same, except the 3 noise cases |
| devices | 12 (one is docker) | the same | the same |

Both programs also leave the answers of ngspice as they were, and no spoiled folder. Python's verdicts with the
stand-ins:

| Group | Missed | False alarms | Score | Exit |
|---|---|---|---|---|
| schematic | 4 of 14 | 4 of 6 | 0.048 | 1 |
| board | 8 of 12 | 3 of 6 | 0.000 | 1 |
| circuit | 0 of 8 | 0 of 4 | 1.000 | 0 |
| devices | 1 of 6 | 4 of 4 | 0.000 | 1 |

These are the stand-in's rule, not the twin's.

tests/stations.py itself was checked the same way before and after its cases moved to tests/spoiled.json. On all four
groups, the stdout, the logs and the stderr were the same, and the stderr was empty.

## Not done

- It has not run against the real twin or the real docker: the machine was busy. The stand-ins check the words,
  the files and the lines, not the stations.
- The noise cases' values differ from Python's (above).
- The score formula is not proved: it is a float.
- A traceback's text is not reproduced, only its last line and the code 1.
- Docker gets `//tmp/...` from //fullrun (above).
- The tracebacks of Python's own errors in a malformed tests/spoiled.json may name other keys first. spoil reads some
  fields in another order.
- make_goldens.py and the check are Python and shell. They write and check Python's answers, so they must run Python.
  They are not part of a run.
