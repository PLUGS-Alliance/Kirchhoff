# checks: the design checks, in Rattle

The Bench's design checks that need no simulation. So far that is the materials check:

| Python | Rattle | What it does |
|---|---|---|
| `materials/check.py` | `src/board.rs`, `src/grid.rs`, `src/weigh.rs`, `src/report.rs`, `main/materials.rs` | What a device is made of, in grams, from its device file and its routed board; which lists name each metal; what a recycler could pay; where each gram can go. Writes `materials.json` and prints a table. |
| `materials/add.py` | `src/add.rs`, `main/add.rs` | The sum of many devices: a home, a feeder or a country. |
| `materials/test.py` | `tests/lib.rs`, `main/test.rs` | Its eight tests: as `#[test]` functions on copies in `tests/given/`, and on the live files as `materials_test`, which `live_test` runs. |

These replaced the Python on 21 December 2026: `materials/check.py`, `add.py` and `test.py` are deleted, and every
caller calls these. Their last version is in git's history.

```sh
BAZEL=bazel
FLAGS="--disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
$BAZEL run $FLAGS //checks:materials -- devices/micro-inverter.json results/micro-inverter [--out F] [--count N] [--before F]
$BAZEL run $FLAGS //checks:add -- 1000=results/micro-inverter/materials.json [--out F]
$BAZEL test $FLAGS //checks:golden_test //checks:live_test
```

Each program takes the same arguments as its Python, writes the same file byte for byte, prints the same lines, and
ends a fault with the same last line and exit status (1 for a fault, 2 for a wrong argument).

## Facts are in a file

`materials/check.py` kept its facts in the code: the marks' spreads, the grid, the densities, the solder's make-up, the
glass share, the joint's figures, the places, the streams, the metals and their names on the lists, the scrap grades.
They are now in `materials/check.json`, which both languages read. check.py was changed only to read them; its output
on 17 cases was byte for byte what it was before (see below). The Rattle code holds no figure, part name or file name of
one device. The device file, the board, `materials/parts.json` and `materials/market.json` are read as given.

## What is proved

`src/listed.rt` holds the decisions the check makes on the way to its report, each proved in AnTT to mean what
`specs/Lib.antt` says. The proofs are in `proofs/Lib.antt` and `proofs/Invariants.antt`; `bazel build //checks:checks`
checks them.

- `named(word, mineral)`: a list names a metal when one of its minerals begins with one of the metal's names as a whole
  word, check.py's `re.match(rf'{re.escape(word)}\b', mineral)`. Proved both ways: it says yes exactly when the
  mineral begins with the word and one side of the place where the word ends is a word byte and the other is not.
- `word_byte(b)`: what `\w` is, byte by byte.
- `reached(stream, potted, is_box)`: a place's mass has somewhere to go when the place has a stream and the box opens,
  or it is the box.
- `same(a, b)`: the board holds the device file's parts, `set(a) == set(b)`. Proved both ways, through `within` and
  `among`, which are proved both ways too.

The weighing itself (areas, volumes, grams, rounding) is not proved. It is shown equal to the Python instead.

## Equal to the Python

Checked on 21 December 2026, with scripts kept out of the repository:

- **152 devices.** 17 made by hand to reach each branch (the device as it is; `--before` an earlier potted design and
  the same design; `--count`; potted; no case; no lid and no floor; a lid under the blocks, which raises; a lid that
  drops below zero; more parts than the board, which stops; a small board with one part, two plates that overlap, a
  track and two vias, one removed, turned 90, 180, 270, -90 and 450 degrees; small and potted), and the 135 kept
  planted changes of `results/faults/set-1..3.json` applied to the device. For each: the file written, the lines
  printed, the exit status and the last line of stderr. 152 of 152 the same; 124 ran, 28 stopped with a fault.
- **The sum.** `add.py` and `//checks:add` on 7 command lines (one file, two, a count with a point, `1e3`, a negative
  count, a word with no `=`, a file that isn't there): all the same.
- **The command lines.** 27 more lines for both programs: missing and extra arguments, options before, between and
  after the plain words, `--name=value`, a prefix of a name (`--c`, `--o`, `--bef`), an option with no value, `--`, an
  unknown option, a count that is no number, `inf`, a file that isn't there, and `--before` given a file without the
  keys it needs. All the same.
- **`//checks:golden_test`** keeps this without Python: copies of the files read (`tests/given/`, the larger in pieces
  of 30 kB, since Rattle can't yet prove a function that holds a string of much more than 48 kB) and the sha256 of what
  the Python wrote and printed for the 17 hand-made cases and 3 sums (`tests/golden/expected.json`). It also holds
  test.py's eight tests and a test of `named` against 29 answers of Python's `re`.

### Each test fails when its twin fails

One fault was planted at a time, in both languages, and both test suites run; then the fault was taken out.

| Fault planted | test.py fails | golden_test fails |
|---|---|---|
| A plate covers one row more (`draw`) | copper counts once | copper counts once; each case and each sum is Python's |
| A track's width is halved (`draw`) | the board agrees with another count | the same; each case and each sum is Python's |
| A part's listed mass is 200 mg more (`parts.json`) | each part closes | each part closes |
| A part that parts.json lacks is passed over (`weigh`) | each kind is there | each kind is there |
| `by` drops the first row | nothing is lost | nothing is lost; each case and each sum is Python's |
| `add` drops the count from the grams | devices add up | devices add up; each sum is Python's |
| A list's minerals are not lowercased (`critical`) | a list is read as it is written | the same; each case and each sum is Python's |
| A price's address is `http://` (`market.json`) | prices have a day and a place | prices have a day and a place |

No other test failed in either language. A listed mass is not in the report, so the equality tests didn't see that one.

### On the live files

`materials_test` (`main/test.rs`) runs the same eight checks on the files in the tree: `materials/*.json`, the
micro-inverter's device file and its routed board. `//checks:live_test` runs it under `bazel test`. On 21 December
2026, before test.py was deleted, both passed all eight on the live files. Then a fault was planted in a copy of the
files, one at a time, and both were run on it; the same checks failed in each:

| Fault planted | The checks that failed, in both |
|---|---|
| The first kind's listed mass is doubled, and 200 mg more (`parts.json`) | each part closes |
| The first price's address is `http://` (`market.json`) | prices have a day and a place |
| The first price has no day (`market.json`) | prices have a day and a place |
| A kind of chip is renamed, so `parts.json` lacks it | each kind is there; nothing is lost; devices add up |

Their words after the name differ only where test.py's `assert` printed a value that the check doesn't need.

## Calls made, and why

- **numpy's floats and Python's.** check.py sums most figures as Python floats, but two rows are numpy float64: the
  box's shell (`np.prod`) and the silicone that fills it. CPython 3.13's `sum` adds Python floats with Neumaier's
  compensation and numpy's plainly, and `round` differs too (Python's is exact; numpy's is `rint(x * 10^n) / 10^n`).
  `src/num.rs` carries which kind each figure is and does what Python does with it. Checked on 20,000 random sums and
  200,000 roundings against Python before it was used.
- **A word byte past ASCII.** Python's `\b` reads a character past ASCII as a letter when it is one. The proved check
  works on bytes and takes every byte past ASCII as a word byte: the same for letters such as é, not for marks such as
  an em dash. Every mineral on file is ASCII.
- **`materials/test.py` imported `station`**, a module that had become `check.py`, so it could not run. It imported
  `check as station` from then until it was retired. That was the only change to it.
- **`PASTE`** in check.py is read into `check.json` but nothing uses it, in either language.
- **The program's name in an argument fault** is `check.py` or `add.py`, as the Python prints it, so that the two print
  the same line. `-h` is not served.
- **Where the files are.** The programs read `materials/check.json`, `parts.json` and `market.json` from
  `$KIRCHHOFF_ROOT`, or under `bazel run` the workspace, or the nearest folder above that holds `materials/check.json`.
- **The golden `--before` files.** For `before-filled` the test keeps only the three figures `--before` reads from
  `materials-filled.json` (`tests/given/filled.json`); for `before-same` the kept `materials.json` was not potted,
  which the test gives as a one-line stand-in.

## Not done

- The weighing is shown equal, not proved.
- The design checks in `bench/` (completeness, the control board's rules) are gates/'s. The materials check is the only
  design check that was in `materials/`.
