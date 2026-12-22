# Moving the Bench's Python to Rattle: a plan

David asked on 20 December 2026: why is any of this in Python, when Kirchhoff is written in Rattle? This file answers that and plans the move.

His decision, the same evening: "Unless there is critical reason for other language. Go with rattle everywhere". So every Python file moves, not only the graders. The port started that night with the specification loader, the builder, and the gates and the score. The Python stays only until each port is shown to give the same results, as the reference to compare against.

## Why it is in Python

Kirchhoff says of itself: "The checks are in Rattle." The Bench broke that rule, and nobody decided to break it. The Bench was built in one day, 20 December, to grade the designs that models hand in. Three things pushed it into Python:

1. **Rattle can't start a process.** Its guide says so under "What is missing". The Bench has to run ngspice, which runs inside KiCad's Docker image. It also has to ask a model for a design, which it does through the `claude` command. Neither can start from Rattle. The twin has the same limit, so it writes a deck, a Python script runs ngspice, and the twin judges the answer.
2. **The twin's stations knew only the reference.** Its circuit, chip and firmware stations find parts by the reference's designators, such as `Q7` and `K1`. A model's design has its own names. To grade any design of the family, the Bench wrote its own decks and judges in Python. It did not teach the twin to find parts by kind and net.
3. **Speed.** A Rattle build verifies the whole crate after every edit. Python, numpy and its FFT let one day's work produce a running grader.

Tonight's helpers then wrote the ten stages in Python, following the Bench's pattern.

One correction to an earlier note: the twin is not plain Rust. Its `.rs` files are Rattle's Rust dialect, built by Rattle's compiler (`rattle_binary`). Rattle checks them for memory safety but proves nothing about what they compute. Only `board/`, `circuit/`, `units/` and `control/` are proved against a specification.

## What proving the grader would give, and what it can't

A proof would show, for every design and not only the ones tried:

- The score is exactly the written formula of the figures, so a failed gate scores 0 and a better figure never lowers the score.
- Every limit that a grader uses comes from the pinned specification. None is defaulted or typed into the code.
- The builder adds to a hand-in only the given control board, and refuses a hand-in that breaks a stated rule.
- Each verdict follows from its figure and its limit.

A proof can't show that the physics is right. Whether ngspice's models, the heat model or a stage's world matches a real unit is a question for the lab, for stages 4 and 5, and for the loop review. As Kirchhoff's README warns, a wrong specification still proves.

## Each Python piece, and where it goes

Lines are Python lines on `whole-bench` tonight.

| Piece | Lines | What it does | Goes to | What a proof gives |
| --- | --- | --- | --- | --- |
| `bench/spec.py` | 290 | loads the pinned class and the limits file, composes a design with a profile | **Rattle, proved**: a `spec` crate that the twin reads | every limit comes from the pinned file; a missing key is refused; amounts are exact |
| `bench/score.py` (the formula) | ~120 of 288 | completeness (since version 2 of the Bench, what the safety rows leave) × the weighted geometric mean of five figures | **Rattle, proved** | the score is the formula; a gate fails to 0; it rises with each figure |
| `bench/complete.py` | 142 | the gates: what a working device must have | **Rattle, proved**, beside `circuit/` | each gate is a written property of the circuit's graph |
| `bench/small.py` | 448 | the control board's rules: pins, supplies, senses | **Rattle, proved** | the board's rules hold for any hand-in |
| `bench/family.py` + `family.json` | 441 | builds a hand-in into a device file | **Rattle, proved** | the builder adds only the given board |
| `bench/deck.py`, `judge.py`, `stations.py`, `solve.py` | 1,146 | writes ngspice decks for any design, judges the answers, FFT | **the twin's circuit check**, taught to find parts by kind and net; Rattle, unproved at first | one circuit check instead of two. The verdict layer can be proved once the figures are read |
| `bench/classspec.py`, `scorecard.py` | 351 | scores against the class's rows, writes the scorecard | the scoring part: **Rattle, proved**. The writing stays as glue | the class score is a formula of the rows |
| stages 1 to 10 (`stages/s*.py`, `common.py`, `place.py`, `bench_device.py`) | 4,286 | each stage's world, its pool and its judge | **Rattle**: the judges and the stamp first, then the world generators, with a random-number generator written in Rattle. Each pool file is hashed and stamped | a stage's verdict follows from the pool. Whether the world is right remains a matter of sources and marks |
| `bench/grade.py`, `bench/mcp.py` | 236 | one call that grades, over MCP | **tools on Kirchhoff's MCP server** (`server/`, already Rattle), which starts ngspice through the `run` crate | one engine |
| `bench/ask.py` | 125 | gets a design from a model through `claude -p` | **Rattle**, starting `claude` through the `run` crate | none needed: it judges nothing |
| `tests/spice.py`, the ngspice runner in `solve.py` | ~80 | runs ngspice in Docker | **Rattle**, starting Docker through the `run` crate. ngspice itself stays a C program in KiCad's image | none |
| `runs/log.py`, `review/check.py` | 299 | the time and token log, the loop-review gates | **Rattle** | bookkeeping, not grading |
| `bench/faults/`, `bench/test.py`, `tests/*.py` | ~2,600 | plants faults, tests | **Rattle**: `#[test]` functions and golden files | |
| `viewer/`, `papers/`, `materials/`, `firmware/build.py`, `stations_table.py`, `keep.py`, `compare.py` | ~3,200 | pictures, papers, build scripts, tables | **Rattle**, last | they show results and grade nothing |

All of it moves. About 5,000 lines decide a score, and about 1,500 of those go into proved crates. The other 8,900 lines are runners, tests and presentation; they move after the graders.

What stays in another language, and why:

| What | Language | Critical reason |
| --- | --- | --- |
| ngspice | C, in KiCad's Docker image | for now only. Porting it and the other simulators into Rattle belongs to the session "Whole-stack Rattle integration", on its own branch. Until then Rattle starts it, and a proved checker can test each answer against Kirchhoff's laws |
| `claude`, `git`, `docker` | their own | programs that Kirchhoff starts, through the `run` crate. Rattle can't start a program itself, so `run` calls libc's `posix_spawnp`, which no proof covers |
| HTTPS to a model | none | Rattle has no TLS, so the model's turn goes through `claude` |

## What Rattle can't do yet, and what that costs

| Gap | Where it bites | Way round |
| --- | --- | --- |
| No process start | ngspice in Docker; the model's turn; `git` | the `run` crate calls libc's `posix_spawnp` through Rattle's C interface. That call is taken on trust, not proved |
| No TLS | asking a model over HTTPS | start `claude` through the `run` crate |
| Float arithmetic must be proved free of NaN | the score's geometric mean, the judges | prove the score in exact units where it can be, as `units/` does. Elsewhere use `MaybeNan` and prove only the decision layer |
| Few library contracts, for example on what iterators yield | proofs over lists of parts and nets | write loops with indices, as `circuit/` does |
| No FFT, no numpy | distortion and noise | write an FFT in Rattle's Rust dialect, unproved. The ray tracer and zlib show numeric code is feasible |
| Very large functions can exceed AnTT's step limit | the builder, the decks | keep functions small |
| Every build verifies the whole crate | slow edits | the guide's faster loops; port pieces that have stopped changing |

## Order

| Step | What | Rough size |
| --- | --- | --- |
| 0 | Every stamp states which graders are proved. Today none are | an hour |
| 1 | A `spec` crate: the pin, the limits file and profiles, read by the twin instead of `rules` in the device file | 1 session |
| 2 | The score and the gates (`score` formula, `complete`, `small`), proved | 1 to 2 sessions |
| 3 | The builder (`family`), proved | 1 to 2 sessions |
| 4 | One circuit check for any design: the twin finds parts by kind and net, takes over `deck`, `judge` and `stations`, and gets an FFT. This also clears the separation audit's main Rattle item | 3 to 4 sessions |
| 5 | The stages' judges and the stamp in Rattle; the world generators write hashed pools | 4 to 6 sessions |
| 6 | `grade` and the MCP tools on `server/`, starting ngspice through the `run` crate | 1 to 2 sessions |

That is about 11 to 17 sessions. Steps 1 to 3 give the grader's core in Rattle: every limit from the pinned specification, the gates and the score proved, and a builder that adds only the given board. Porting ngspice and the other simulators belongs to the session "Whole-stack Rattle integration". This plan only starts them through `run` and checks their answers. [PROOF.md](PROOF.md) says where proof stops in each layer and what closing each gap takes.

## Where the port stands, night of 20 to 21 December

Each port is merged into `whole-bench` only once it gives the Python's results on every case on file, rechecked by the integrating session. The Python stays, and callers keep using it, until each port has been shown equal; then the callers switch and the Python goes.

| Piece | Crate | State | Equal to the Python | Proved |
| --- | --- | --- | --- | --- |
| the builder, `bench/family.py` | `family/` | merged (53d8b10) | 106 of 106 cases | a device holds only the hand-in and the listed board parts; no path joins the panel's nets to the mains' |
| the specification, `bench/spec.py` | `spec/`, `sha256/`, `run/` | merged (41d7cdf) | 56 of 58 cases; the other 2 differ only in how an error prints | which figure a limit is (profile, then class, then Bench, else refused); SHA-256's word functions, a schedule word and a round, against FIPS 180-4 |
| the gates and the score, `complete.py`, `small.py`, the formula | `gates/` | merged (0818bd7) | 150 devices, 135 of them with planted faults | over the reals: a failed gate scores 0; the score is the formula; the reference scores 1; the score never falls as a figure improves |
| one generator; stages 6 to 10 | `draw/`, `place/` | merged (5dadda3) | byte for byte, every file, at seeds 7, 11 and 13 | xoshiro256** and SplitMix64's integer steps; FNV-1a |
| `grade.py`, `mcp.py`, the stamp | `engine/` | merged (b69f12d) | grade.json and score.json on the device and the reference; one MCP session | a sealed stamp names every field and every file read, with its hash |
| `runs/log.py`, `review/check.py`, `keep.py`, `ask.py` | `runlog/`, `loopcheck/`, `keep/`, `ask/`, with `pyjson/` and `clock/` | merged (4f71cee) | 61, 8, 23 and 26 cases; `ask` with a stand-in for `claude` | the log's chain; review's first gate |
| stages 1 to 5 | `lifecycle/`, `lifecycle/judge/`, beside `place/` | merged (17be0c0); rechecked at seed 13, 36 of 36 files | byte for byte, every file of all ten stages, stamps included, at seeds 7 and 11 (77 files a seed) | the verdict of stages 3 and 4 is the reference's expected misses and false alarms each under 1/2, and reads nothing else; the detection score is never under 0; a plan's chance of a clean pass is in [0, 1] |
| `deck.py`, `judge.py`, `stations.py`, `solve.py` | `circuit_stations/`, `fft/`, `solver/` | merged (cc79416) | every finding on the reference, the device and nine hand-ins, judged from the same ngspice answers; rechecked on two | the FFT's indices stay in bounds; a station passes exactly when all its findings hold |
| `classspec.py`, `scorecard.py`, `stations_table.py` | `classspec/` | merged (9725c49) | every kept design and the profiles' kept results, byte for byte with the stamp swapped | a held ratio lies in its bounds for any binary64; over the reals, a failed gate gives 0, a design best on every figure scores 1, the index never falls as a figure improves |
| the rename of *room* to station | all | merged (9e92dc7) | 24 of 24 Bazel test targets; stages equal | every proof still proves |
| `tests/carry.py`, `stations.py`, `keep.py`, `firmware.py`, `control.py`, `planted.py`, `spice.py`, `bench/compare.py`, `firmware/build.py` | `fullrun/`, `firmware_build/`, `firmware_planted/`, `planted/`, `spoil/`, `compare/`, `pypath/` | merged (3b3fb9f); `firmware/release.py` ported on branch `retire-fullrun`, where the Python was retired on 21 December | a quick run starts the same 44 twin, 3 rustc and 6 Docker calls and writes the same files, dates and seconds aside; keep on the full run of 49ec1ff gives the same files and lines (rechecked); the guard's two specification faults refused by proof in both | each profile's step runs exactly once; the run passes exactly when every code is 0; keep names exactly the failing stations |
| `materials/`, `bench/faults/`, `bench/test.py` | `checks/`, `faults/`, and `#[test]`s beside the crates they test | merged (b42dfa9) | the faults' 156 devices and refusals, prompts and kept files; the materials check on 152 devices; 13 of `bench/test.py`'s 14 tests and all 8 of `materials/test.py`'s, each shown to fail with its Python twin | each planted edit changes exactly what its row says; the check's word and list tests |
| `tests/refusals.py`, `tests/score.py` | `server_tests/`: in process on the server's own session, and the built server over its MCP pipe | merged; the server's session and the refused calls on branch `server-session`; the Python retired on 21 December (branch `retire-server-tests`) | 165 refusal checks, refusals.py's 55 servers' requests and answers and 2,878 boards equal to the Python, again on the day it went; each recorded label worked out again; each of 19 planted faults fails both | a refused call leaves the server's own session unchanged and a call adds at most one line to its log; the score is score.py's formula and never above 1 |
| `tests/kicad.py`, `kicad_read.py`, `client.py` | stay Python | KiCad reads the released board only through its own Python module, `pcbnew`; a reader of our own would defeat the check. `client.py` is how `kicad.py` speaks to the server | | |
| `viewer/model.py`, `sheet.py`, `symbols.py`, `build.py`, `papers/build.py` | `viewer_build/`, `papers_build/`, `page_safe/`, `pyre/`; the page stays JavaScript, which a phone's browser runs | merged (867e396) | every page and paper, byte for byte, on seven scenarios and fifteen results folders; rechecked on three | the page escapes its words; its model can't close the script tag; findings never make a verdict better |

What a port found in the Python is in `review/findings.json`, with a fate for each: a hand-in could replace a board part (`J1_B`), three wiring rules the brief never stated, a stage 3 verdict that rests on one draw.

## Tonight's separation fixes

They landed in Python first, before David's decision, and they are what the port copies:

1. The separation lives in the data and in the call: the pinned class, the limits file, the four profiles, `family.json`, `kinds.json` and `grade(design, spec, profile) → stamped score`. The Rattle crates read the same files.
2. The fixes on the twin's side go straight into Rattle, because the twin is Rattle: the touch voltage read from the specification, parts found by role, and stable finding ids.
3. Each Python module stays until its Rattle port gives the same results on every design on file. Then the callers switch and the Python goes.

## Retiring the Python, from 21 December

David's word, 21 December: "Yes, retire the Python." Each Python file of the Bench goes, once its Rattle twin has matched it on one full run.

How one file goes:

1. Every caller (a script, a README, a BUILD file, a test, another tool) runs the Rattle twin.
2. The twin's output is checked against the Python's on the current tree: byte for byte, or with each masked field named (times, a tool's date line).
3. Tests that ran the Python are ported to `#[test]`s, or dropped where a Rattle test already holds the same thing.
4. The `.py` file is deleted, with its mentions in READMEs.

How "one full run" is read: the twin's stations are the same program whichever orchestrator starts them, and the plan of `//fullrun:carry` is held to `tests/carry.py`'s commands for the quick and the full run by golden tests. So the full run is made once, by `//fullrun:carry`, and every step after the stations (keep, stages, class-spec, scorecard, papers, viewer, checks) is run in both languages on its output and compared. Then the Python goes.

The stamp: the Rattle stamp adds the profile, the inputs and whether the grader is proved. Once the stages go, it is the stamp of every kept result, and the kept results are made again by Rattle.

| Group | Python | Its twin | Waits for |
| --- | --- | --- | --- |
| Viewer, papers, materials | `viewer/*.py`, `papers/build.py`, `materials/*.py` | `viewer_build/`, `papers_build/`, `checks/` | nothing: retired on 21 December, below |
| Stages | `stages/*.py` | `place/`, `lifecycle/`, `worlds/`, `draw/` | nothing: retired on 21 December, below. The four files kept for the grading group's Python went with it |
| Full run | `tests/carry.py`, `stations.py`, `keep.py`, `firmware.py`, `planted.py`, `control.py`, `spice.py`, `bench/compare.py`, `stations.py`, `deck.py`, `solve.py`, `judge.py`, `small.py`, `spec.py`, `firmware/build.py`, `release.py` | `fullrun/`, `circuit_stations/`, `gates/`, `spec/`, `firmware_build/`, `firmware_planted/`, `planted/`, `compare/`, `spoil/` | nothing: retired on 21 December, below. `tests/spice_inside.py` stays (below) |
| Grading and tools | `bench/score.py`, `grade.py`, `ask.py`, `mcp.py`, `keep.py`, `spec.py`, `classspec.py`, `scorecard.py`, `stations_table.py`, `complete.py`, `small.py`, `family.py`, `faults/faults.py`, `review/check.py`, `runs/log.py` | `engine/`, `spec/`, `classspec/`, `gates/`, `family/`, `faults/`, `ask/`, `keep/`, `loopcheck/`, `runlog/` | nothing: retired on 21 December, below. `spec.py` and `small.py` stayed for the full run's Python and went with it |
| The Bench's tests | `bench/test.py` | `#[test]`s, and live tests over the tree for facts written once (`//once:live_test`) and the kept scorecard (`//classspec:scorecard_live_test`) | nothing: retired on 21 December, below |
| The server's tests | `tests/refusals.py`, `score.py`, `server_tests/write_tries.py`: **retired 21 December**. `tests/client.py` stays (below) | `server_tests/` | done. On that day's tree: 165 refusal checks with the same names and order, and every request byte for byte; each of the 2,878 boards with the same verdict, and the score 0.889; every file `write_tries.py` writes the same bytes as recorded. 25 planted faults, each failing a Rattle test. score.py's draws stay as recorded data, see `server_tests/README.md` |
| Goldens and trials | `spoil/make_goldens.py`, `spoil/check/`, `control/trials/seven.py`, `example/switched_load.py`: **retired 21 December** | the goldens they made, kept as data; `//control/trials:seven`; `//example:switched_load` | nothing: retired on 21 December, below |
| The class test | `tests/second-class/run.py`, added on 21 December with the class files: **retired 21 December** | `second_class/` | nothing: retired on 21 December, below |

What stays in Python, and why:

- `tests/kicad.py` and `tests/kicad_read.py`: KiCad's files are read only through KiCad's own Python module, `pcbnew`. Rattle can't load it.
- `tests/client.py`: the MCP client that `tests/kicad.py` speaks to the server through. Nothing else uses it: the example went to Rattle on 21 December.
- `tests/spice_inside.py`: it runs inside KiCad's image, where //solver:docker starts it, and loads ngspice's shared library (`libngspice.so.0`) through Python's `ctypes`. The image has no `ngspice` program and no Rattle; the image's own Python is what can drive the library. engine/engine.json's `adapters.solver` names it.

### Viewer, papers and materials: retired on 21 December

Nine files went: `viewer/build.py`, `model.py`, `sheet.py`, `symbols.py` and `test.py`, `papers/build.py`, and
`materials/check.py`, `add.py` and `test.py`. Nothing of this group stays in Python. `viewer/look.mjs` stays in
JavaScript, which a browser runs.

Each twin was shown equal to its Python. The Python ran on the tree as it was before (commit 67650e0), with CPython
3.13, which has numpy. The twin ran on the tree as it is after.

| Python | Its twin now | Shown equal on |
| --- | --- | --- |
| `viewer/build.py`, `model.py`, `sheet.py`, `symbols.py` | `//viewer_build:viewer_build_cli` | 21 pages: the micro-inverter on its run, the other six cases of test.py (a copy of the run, a part nobody has seen, no hints, fewer parts, no board, the made-up findings), and the device on each of 14 other folders under `results/`; with the line each printed and each `--check`. Every `--check` the same; each page and line byte for byte but in two places: the stamp's hash (it sums the builder's sources and `bench/stations.json`, which changed), and the sentence of `scores.js` that names the papers' builder |
| `papers/build.py` | `//papers_build:papers_build_cli` | the five papers of a copy of `results/micro-inverter`, the line it printed and `--check` on the copy: byte for byte, but the declaration's sentence that names the papers' builder |
| `materials/check.py`, `add.py` | `//checks:materials`, `//checks:add` | the device, `--count 1000`, `--before` the filled box, a sum of one file and of two: every file written and line printed byte for byte. A results folder that isn't there, and a sum's word with no `=`: the same last line and exit status, where the Python printed its traceback too. The kept `results/micro-inverter/materials.json` is what `materials/README.md`'s first line writes |
| `viewer/test.py` | `//viewer_build:viewer_check`, run on the tree by `//viewer_build:live_test` | the same 29 lines on the live files, but the box's line, which names the builder; then six faults planted one at a time in the factory's files and `style.css`, and each made the same check fail in both, with the same lines (`viewer_build/README.md`) |
| `materials/test.py` | `//checks:materials_test`, run on the tree by `//checks:live_test`; `//checks:golden_test` on copies | the same eight passes on the live files; then four faults planted one at a time in `parts.json` and `market.json`, and each made the same checks fail in both (`checks/README.md`) |

The checks of test.py that a Rattle test already held: `//viewer_build:golden_test` held the page's checks that read
the model (what the page lacks of the device file, what the schematic joins, what lies on what, the parts off the
board, the figures and the names they give, the scores, materials and box, the network, home paths), the same bytes,
and `--check` on a page in step, changed by hand and with a changed device file. `//checks:golden_test` held all
eight of materials/test.py's, on copies. These were held by no test, and are now in `viewer_check`, which
`live_test` runs: the board beside the factory's Gerber and drill files, what each track ends on, the page's colours
at 4.5 to 1 in both themes, the page under 3 MB, and test.py's cases on the live device (a part nobody has seen, no
hints, fewer parts, no board, the made-up findings). The eight materials checks now run on the live files too.

The callers switched:

- `viewer/README.md`, `materials/README.md`: the commands are `bazel run` of the twins, and `bazel test` of the live
  tests.
- `bench/stations.json`: the papers' and the materials' checks are made `by` `papers_build/` and `checks/`.
  `STATIONS.md` was made again from it, and both of its generators agree on it.
- `GAPS.md` (gap 6), `DATA-MODEL.md` (the check of marks and sources), `twin/README.md`, the root `README.md`:
  they name the twins.
- `viewer/scores.js` and the declaration in `papers/micro-inverter.json`: the sentence that names the papers' builder
  names `papers_build`.
- The twins' own READMEs, BUILD files and comments: they say the Python is retired.

No program, BUILD file or JSON plan (`tests/run.json`, the full run's plan) called these files.

Left as they are, in files that other work owns or that are records:

- `review/findings.json`, gap 6's `why`: "`papers/build.py` draws the box". It is the review's record, and the kept
  `results/micro-inverter/scorecard.json` copies it.
- `classspec/tests/given/stations.json` and `classspec/tests/golden/STATIONS.md`: the frozen copies of the gates'
  names group name `papers/build.py` and `materials/check.py` in `by`.
- `DATA-MODEL.md`'s and `STATIONS.md`'s dated notes of what changed, which name the files as they were.
- `results/` and `runs/`, which this work only read.

The calls made, and why:

- **The stamp sums the Rattle builder's sources** (`viewer.json`'s `own`, by path from the root: the page's files
  and `viewer_build/src/*.rs`). A page is out of step when the code that decides its bytes changes. Every page's
  stamp id changed once.
- **The live tests are a rule of ours** (`live.bzl`), since Bazel 9 has no `sh_test` here. It runs a checker with
  `$KIRCHHOFF_ROOT` at the runfiles' root, where the files named in `data` stand at their paths. The root's
  `BUILD.bazel` names those files by folder, because no folder under `results/` may have a BUILD file.
- **The checkers are command lines and are not proved**, as viewer_build's and checks' other command lines are not.
  Their checks are test.py's own method, in code: the pairs of text and ground and the least ratio of 4.5 to 1, the
  limit of 3 MB, the tolerance of 0.002 mm.
- **Comments that say which Python a piece of Rattle is a port of stay.** They say where the code came from, and
  git's history has the Python.
- **The declaration's sentence names `papers_build/`.** Until the papers are made again, the kept
  `results/micro-inverter/papers/declaration.md` differs from what they would be in that sentence, and
  `papers_build_cli --check` on that folder says it is out of step. This work doesn't write to `results/`, and the
  full run doesn't make the papers: `bazel run //papers_build:papers_build_cli -- devices/micro-inverter.json
  results/micro-inverter` makes them again, which changes that one sentence.
- **materials_test's words after a failing check's name** say what failed, where test.py's bare `assert` printed a
  value. The checks and their verdicts are the same.

### Stages: retired on 21 December

Eleven files went: `stages/run.py`, `place.py`, `s01_design.py`, `s02_supply.py`, `s03_assembly.py`, `s05_teardown.py`,
and `s06_house.py` to `s10_country.py`. `//place:stages` runs all ten stages in their place: stages 1 to 5 in
`lifecycle/`, 6 to 10 and what all ten share in `place/`, the draws in `draw/`.

Four files stayed, only because the grading group's Python imported them, and went with it later the same day
("Grading and tools", below):

| Kept | Imported by | What of it they use |
| --- | --- | --- |
| `stages/common.py` | `bench/grade.py`, `score.py`, `classspec.py`, `scorecard.py`; `review/check.py`; `s04_test.py` | `stamp()`; `sha()` (grade.py); `stamped()` (review/check.py); `world()` and `ROOT` (s04_test.py) |
| `stages/draw.py` | `bench/classspec.py`, `scorecard.py`, `faults/faults.py`; `common.py` | `Draw` |
| `stages/s04_test.py` | `bench/stations_table.py`'s `facility()` | `STATIONS`, `RIGS`, `limits_from_specification()` |
| `stages/bench_device.py` | `s04_test.py`, as it loads | `device()`, `number()` |

`stages/pool/` stays too: it is the stages' pool, data that `place/` reads and the stamp hashes.

Each twin was shown equal to its Python before the Python went. Each pair ran on the same tree, the Python under
CPython 3.11 with numpy, the twin as Bazel built it: the full runs on 8605ba3; the quick and partial runs on eaac6cb,
which added the task below to the twin; the task's cases on a copy of 8605ba3, with the twin of eaac6cb.

| Run | Files | Byte for byte | Equal with a named mask | Different |
| --- | --- | --- | --- | --- |
| all ten stages, seed 7 | 77 | 31 | 46 | 0 |
| all ten stages, seed 11 | 77 | 31 | 46 | 0 |
| all ten stages, seed 13 | 77 | 31 | 46 | 0 |
| `--quick`, seed 7 | 77 | 31 | 46 | 0 |
| `--only 2 6`, seed 11 | 16 | 7 | 9 | 0 |
| a stage's task for a model: 15 cases | 65 | 47 | 18 | 0 |

The masks, and no others:

- `at`, the clock time that begins each JSON line of a part's log;
- `seconds`, each stage's run time in `stages.json`, and in a model's kept answer and its printed line;
- `asked`, the minute a model was asked, in its kept answer.

The stamps needed no mask: both languages wrote the same 8 fields, read from `engine/engine.json`, so the same id. No
hash needed one either. The lines each printed were the same but their seconds, and so were the exit statuses (1 at
every seed: stage 1 fails on Hydro-Québec's trip, gap 28). The Python took about 4 min 47 s for seed 7, the twin 16 to
20 s. The kept `results/stages` were equal to the twin's seed 7 run with the same two masks.

The task cases ran with a stand-in for `claude` that kept what it was given and answered as each case asked; no model
was called. They were `--prompt` for stages 2 to 5; `--ask` for stages 2 to 5; stage 2 with an answer that has no JSON,
broken JSON, no usage, a whole-number cost, text around the JSON, and no output at all; and stage 3 with `BENCH_DESK`
set. The prompts, what the stand-in was given, the prompt's hash, each kept answer, each line printed, the exit status
and each refusal's words were the same.

After the eleven files went, and on the final tree:

- `//place:stages` at seed 7 against the kept `results/stages`: the same 77 files, equal but `at`, `seconds`, the
  stamp's `bench` and `id`, the predictions' hashes (`predictions.sha256`, each `predictions_sha256` and the short hash
  in each stage's "registered" line), and each place file's hash in `place_file`. Each of these changed because a file
  it hashes changed: the deleted `.py` files were graders, and each `places/*.json` and `worlds/*.json` note now names
  only the Rattle as its reader. No figure, verdict or score changed.
- `python3 bench/stations_table.py --check`, `python3 review/check.py` and `python3 bench/scorecard.py` print what they
  printed before; the grading group's modules all import. The scorecard differs from the kept one only in its stamp's
  `bench` and `id`.
- From `bench/test.py`: `each_fact_is_written_once` and `a_requirement_names_a_figure_that_is_there` pass.
  `the_scorecard_is_of_this_run` fails, as it does after any change to a grader's file, until the kept results are
  made again (below).

The self-test that `stages/run.py` ran before every run (`common.self_test`) is now a `#[test]` in both crates,
`the_self_test_that_run_py_ran` in `place/src/tests.rs` and `lifecycle/src/tests.rs`: the detection score at 0 and 1,
the tester's catch at 0, 1 and a skill of 0 (0.7), the coverage of two segments, and the spread of 0 to 100. A
tester's 0.7 changed to 0.6 made the place test fail. `common.en`, the self-test's last line, has no twin: no stage
uses it. `draw.py`'s own self-test values were already in `draw/src/tests.rs`.

What `bench/test.py` checks of the stages, for the helper who ports it (none of it runs a stage's Python):

- `each_fact_is_written_once`: `engine/engine.json` holds the graders' list, with the stages' Python pattern in it,
  and no other file holds a quoted copy of that pattern; stage 8's rule words ("under 300 s (H1", "over 20 % (H1)", "more
  than 20 % in 1 s") are only in the limits file, which `place/src/s08.rs` reads; the stamp's fields and the pool's
  folders are only in `engine/engine.json`, where `stages/common.py` once had copies.
- `a_requirement_names_a_figure_that_is_there`: `scorecard.look_up` refuses stage 99 and a renamed figure of stage 5's
  "teardown check", reading `results/stages/NN-name/summary.json`.
- `the_scorecard_is_of_this_run`: making the scorecard again from `results/micro-inverter` gives the kept one; the
  scorecard reads `results/stages/stages.json` and the stamp.

The callers switched:

- `stages/README.md`, `place/README.md`, `lifecycle/README.md`: the commands are `bazel run //place:stages` (a full
  run, `--quick`, `--only`, `--prompt`, `--ask MODEL`) and `bazel test` of the crates, with the disk cache's flags.
  `stages/README.md` lists the four kept files and what of each is used.
- `draw/README.md`, `DATA-MODEL.md` (the Place, World and Stamp rows, the readers of the graders and of stage 8's
  words, the copies between a program and its port), `ENGINE.md` (the graders' row): they name the Rattle crates as the
  stages' code.
- `lifecycle/BUILD.bazel`, `place/BUILD.bazel`, `place/main/main.rs`: they say the Python is retired.
- The note in `places/*.json` and `worlds/*.json` names the Rattle crates as the readers; `worlds/test.json`'s names
  `classspec/` and the kept `s04_test.py` too.

No BUILD file, JSON plan (`tests/run.json`, the full run's plan, `bench/stations.json`) or other program ran
`stages/run.py` or a deleted stage.

Left as they are, in files that other work owns or that are records:

- `bench/scorecard.py` and `classspec/src/scorecard.rs`: the refusal "run python3 stages/run.py --only N", and a
  docstring "as `stages/run.py` left them". The grading group's and the class specification's. The words should name
  `//place:stages`.
- `family/README.md`, step 6: `stages/s02_supply.py` among the callers of `family.build`. Stage 2 is in Rattle now.
- `gates/README.md` ("switching `stages/` to the `gates` program"), `engine/README.md`, `circuit_stations/README.md`,
  `loopcheck/README.md`, `classspec/`'s comments, `bench/classspec.py`, `bench/stations_table.py`, and the "about"
  text of `bench/weights.json`, `bench/classspec.json`, `bench/scorecard.json` and `requirements/specification.json`:
  they name `common.py`, `draw.py`, `s04_test.py` or `bench_device.py`, which are kept, so they stay true for now.
- `faults/src/tests.rs`: a comment with the Python line that printed its golden values; `stages` stays on its path
  for `draw.py`.
- `review/findings.json`: a fate names `stages/s03_assembly.py` as where a change landed. It is the review's record.
- `stages/pool/s04-units.json`: its note names `stages/s04_test.py` NOMINAL, which is kept. A change to a pool file
  would change the pool's hash in every stamp.
- `results/` and `runs/`, which this work only read.

The calls made, and why:

- **A stage's task for a model came across.** `--ask` and `--prompt` were the one thing of stages 2 to 5 that only the
  Python did; deleting it would drop a capability the README names. `//place:stages --only N --prompt` prints the task
  and `--ask MODEL` asks it once (`place/main/ask.rs`), each stage's prompt and system words in its `lifecycle/` file.
  It starts `claude` through `//run`, or the program in `BENCH_CLAUDE`, as `//ask` does. It has no timeout, because
  `//run` has none; the Python waited 1,800 s.
- **`s04_test.py` and `bench_device.py` stay with `common.py` and `draw.py`.** `bench/stations_table.py` imports
  `s04_test` for stage 4's facility in `STATIONS.md`, and this work may not edit it. `classspec/`'s stations table
  (`classspec/cli/stations_table.rs`) already reads the same from `worlds/test.json`.
- **The stages keep their 8-field stamp.** The plan above says the Rattle stamp is every kept result's once the stages
  go. But the scorecard, the class-spec scores and `results/bench/` are still made by Python with `common.stamp()`, and
  `review/check.py` reads them with `common.stamped()`. Moving only the stages to the engine's 11 fields would give the
  kept results two kinds of stamp. The move goes with the grading group, so every kept result changes stamp at once.
- **The graders' list keeps the stages' Python pattern.** The kept files are still graders, and
  `each_fact_is_written_once` checks that `engine/engine.json` holds the pattern.
- **The notes in `places/` and `worlds/` were brought up to date**, although that changes their hashes, because they
  had become untrue. Their figures are as they were.
- **Comments that say which Python a piece of Rattle is a port of stay**, as in the viewer's group.
- **This work wrote nothing under `results/`.** The kept `results/stages`, the class-spec scores in `results/bench/`
  and `results/micro-inverter/scorecard.json` name the graders as they were at 8605ba3. They are out of step in the
  stamp's `bench` and `id` (and, for the stages, the hashes above) until they are made again, as 9c6933d did after the
  last change to the graders: `bazel run //place:stages -- --root "$PWD"`, then the class-spec scores and the
  scorecard. Until then `the_scorecard_is_of_this_run` fails.

What changes when the grading group goes:

- `results/micro-inverter/scorecard.json` and `results/bench/` are made by Rattle (`classspec/`, the engine), with the
  engine's stamp: the profile, every input by its hash, and which graders are proved, so a new id.
- `common.py`, `draw.py`, `s04_test.py` and `bench_device.py` go, and with them the stages' Python pattern in the
  graders' list (and the check of it in `bench/test.py`). `bench/stations_table.py` gives way to `classspec/`'s stations
  table.
- `place/src/common.rs`'s stamp can then take the engine's fields, and every kept result names one kind of stamp.

### Grading and tools: retired on 21 December

Eighteen files went: `bench/score.py`, `grade.py`, `ask.py`, `mcp.py`, `keep.py`, `classspec.py`, `scorecard.py`,
`stations_table.py`, `complete.py`, `family.py`, `bench/faults/faults.py` and `bench/test.py`; `review/check.py` and
`runs/log.py`; and the four files the stages had kept for them, `stages/common.py`, `draw.py`, `s04_test.py` and
`bench_device.py`. No Python is left in `stages/`. Two files of the group stay, `bench/spec.py` and `bench/small.py`
(below).

Each twin was shown equal to its Python before the Python went, on the tree merged with whole-bench (a84059e) unless
the row says otherwise. The Python ran under CPython 3.11 with numpy, the twin as Bazel built it. No model was asked:
a stand-in for `claude`, first on `PATH` and in `BENCH_CLAUDE`, kept what it was given and answered from a file.

| Python | Its twin now | Shown equal on |
| --- | --- | --- |
| `bench/score.py` | `//engine:score` (new: the engine's grade of a hand-in, with score.py's command line and `score.json`) | the reference and a hand-in that can't be built: the printout the same but the seconds; `score.json` byte for byte with the stamp swapped (below) and `seconds` masked |
| `bench/grade.py` | `//engine:grade` | `devices/micro-inverter.json` without its `rules`: the printout the same; 21 files byte for byte; `grade.json` equal but `seconds` and the stamp. The reference hand-in: `grade.json` and `score.json` equal but the seconds and the stamp; the printout the same but the seconds |
| `bench/mcp.py` | `//engine:mcp` | a session of ten messages (initialize, a notification, tools/list, specification, limits, stations by kind, compose, an unknown tool, an unknown profile, stations): byte for byte, with the output folder's path masked; the composed file byte for byte |
| `bench/ask.py` | `//ask`, which now runs `//engine:score` | a hand-in that can't be built, two rounds: the same printout, what the stand-in was given the same, the same 8 files, each `score.json` byte for byte with the stamp swapped. The reference, one round, with ngspice run afresh: the same printout but the seconds, what the stand-in was given the same, the same 48 files, each byte for byte but `score.json`, which is byte for byte with the stamp swapped and `seconds` masked |
| `bench/keep.py` | `//keep` | the table of `results/bench/` (12 lines); the reference kept with `--round 1 --usd 0.5 --model m`, and a hand-in that can't be built kept with no options: the printout, exit status and kept file byte for byte |
| `bench/classspec.py` | `//classspec:classspec_cli` | `results/bench/` before the merge: each of the 10 files byte for byte with the stamp swapped; the table the same but the stamp's id |
| `bench/scorecard.py` | `//classspec:scorecard` | `results/micro-inverter`: byte for byte with the stamp swapped; the same printout |
| `bench/stations_table.py`, `stages/s04_test.py`, `stages/bench_device.py` | `//classspec:stations_table`, which reads stage 4's facility from `worlds/test.json` | `STATIONS.md` the same but its first line, which names the generator |
| `bench/family.py` | `//family:build` (`--derive`) | 42 hand-ins built to the same device file, 64 refused with the same lines; 136 devices derived the same, and 10 refused by both. The hand-ins on file, the 94 cases of `tests/cases.json` and the 135 changes of the fault sets |
| `bench/complete.py` | `//gates/cli:gates_cli complete` | 146 of 146 devices equal as values (gates_cli writes a weight of 3 as 3.0) |
| `bench/faults/faults.py` | `//faults:cli` | `tell` on each kept set, from the verdicts its tally lists: the same printout and `result.json`, each the kept tally byte for byte. `plant` and `review` were shown equal before (`faults/README.md`) |
| `review/check.py` | `//loopcheck` | the kept results: the same standard output and error, exit 0 |
| `runs/log.py` | `//runlog` | 14 steps: the same standard output and exit status but the clock; on standard error, only the program's name and argparse's quotes differ; the logs equal with `at`, `written` and `after` masked |
| `stages/common.py` | the engine's stamp (`engine/src/stamp.rs`), and `place/src/common.rs` for the stages | below: every kept result now has the engine's stamp |
| `stages/draw.py` | `//draw` | the golden values in `draw/src/tests.rs`, which the Python printed |

"The stamp swapped" means: the Rattle stamp has the Python's eight fields with the same values (`specification`,
`specification_files`, `limits`, `tests`, `bench`, `pool`, `weights`) but `id`, and adds `profile`, `inputs` and
`proved`; the Python's stamp was put in its place, and then the file was compared byte for byte. The masks, and no
others: `seconds` (a score's, and each station's), the clock in the run log, the output folder's path, and the
stamp's `id`, which covers the added fields.

#### bench/test.py

Each of its 15 checks is now a Rattle test. Thirteen were ported before as `#[test]`s on frozen copies of the files
they read, each with a fault planted in both languages (`family/bench/README.md`). The other two read the live tree,
which a Bazel test's pinned copies can't show, so each is a live test in a new tree mode of `live.bzl`:

| Check | Where it lives now | Faults planted in a scratch clone |
| --- | --- | --- |
| `units`, `noise_has_a_margin` | `//gates:bench_test` | (before) |
| `the_reference_is_whole`, `last_night_lacks_its_relays`, `names_dont_matter`, `a_fuse_in_each_line`, `the_control_board_holds`, `two_switches_may_share_a_place`, `the_faults_that_got_through_once`, `a_part_on_the_controls_ground_is_in_the_deck` | `//family:bench_test` | (before) |
| `a_planted_number_keeps_its_source` | `//faults:golden_test` | (before) |
| `the_scorecard_adds_up`, `a_requirement_names_a_figure_that_is_there` | `//classspec:bench_test` | (before) |
| `each_fact_is_written_once` | `//once:live_test`: `once/`, with its table in `once/once.json` | the clamp of a ratio copied into `classspec/src/best.rs`; the clamp taken out of `engine/engine.json`. Each failed with the Python's words, and the Python failed with the same words on the same clone; it passed again when each was taken out |
| `the_scorecard_is_of_this_run` | `//classspec:scorecard_live_test`: `scorecard --check` | one byte of the kept scorecard changed by hand; one miss taken out of `results/faults/set-3.json`. Each failed; it passed again when each was taken out |

#### The callers switched

- `bench/README.md`, `ENGINE.md`, `requirements/README.md`, `viewer/README.md`, `GAPS.md`, `DATA-MODEL.md`: the
  commands are `bazel-bin/engine/score`, `grade`, `mcp`, `bazel-bin/ask/ask` and `bazel run //classspec:scorecard`, with
  the disk cache's flag; the readers in "Facts written once" and the Stamp row name the Rattle; the facts check is
  `//once`.
- `bench/stations.json`: `completeness` is made `by` `gates/`, and `heat-estimate` by `circuit_stations/`. `STATIONS.md`
  was made again from it with `//classspec:stations_table`.
- `ask/`'s default scorer is `bazel-bin/engine/score` (`ask/src/main.rs`); the faults' command line finds the root by
  `bench/faults/faults.json` and says that `run` is not ported; the scorecard's refusal names `//place:stages`.
- The twins' READMEs (`engine/`, `ask/`, `keep/`, `classspec/`, `family/`, `family/bench/`, `faults/`, `gates/`,
  `spec/`, `draw/`, `place/`, `circuit_stations/`) and the `stages/README.md` section on the kept files: they say the
  Python is retired and how each twin was shown equal. `family/README.md` step 6 and `gates/README.md` step 4 are
  done.
- The "about" notes of `bench/circuit.json`, `classspec.json`, `scorecard.json`, `functions.json`, `family.json`,
  `weights.json`, `faults/faults.json`, `faults/shown.json` and `requirements/specification.json`: they name the
  Rattle as the reader.
- `engine/engine.json`: the graders' list loses `stages/*.py` and gains `engine/adapters/*` and `engine/engine.json`;
  the `python` adapter and `weights_else` went before (with the score binary), and its notes name the Rattle.
  `once/once.json` loses its first fact, the stages' Python pattern in the graders' list.

No BUILD file or JSON plan (`tests/run.json`, the full run's plan) ran these files.

Left as they are, in files that other work owns or that are records:

- The full run's Python imports `bench/spec.py` and `bench/small.py`, which stay; none imports a deleted file.
- `requirements/limits/micro-inverter.json`: eight sources read "ours, bench/score.py: ..." or "ours, bench/complete.py:
  ...". They say where each figure was first set, and the limits file is the Specification port's, by hash.
- `worlds/supply.json`: two sources name `bench/score.py`, where the plain parts' prices came from.
- `stages/pool/s04-units.json`: its note names `stages/s04_test.py` NOMINAL, where the units were drawn. A change to a
  pool file would change the pool's hash in every stamp.
- `review/findings.json`, and the dated notes in `DATA-MODEL.md` and `bench/stations.json`, which name the files as
  they were.
- The frozen copies under `given/` and `golden/`, which hold the files as they were on the day each test was made.
- Comments that say which Python a piece of Rattle is a port of.
- `runs/`, which this work only read.

#### What stays in Python, of this group

- `bench/spec.py`: the Specification port in Python. `bench/stations.py`, `judge.py`, `firmware/build.py`,
  `tests/carry.py`, `tests/firmware.py`, `tests/stations.py` and `tests/control.py` import it; they are the full run's,
  and it goes with them. `//spec` is its twin and every Rattle reader uses that.
- `bench/small.py`: the control board's rules in Python. `bench/stations.py` imports it for the `small` station; it
  goes with the full run's Python. `gates/`'s `small` is its twin.

Both went later the same day, with the full run's Python ("Full run: retired on 21 December", below).

#### The kept results, made again with the Rattle twins

On the final tree (8fb659f), each kept result was made again by its twin:

- `results/stages`: `bazel-bin/place/stages --root "$PWD"`, seed 7, exit 1 as before (stage 1 fails on
  Hydro-Québec's trip, gap 28). The same 81 files; the four kept model answers under `answers/` untouched. Against the
  kept files: 5 byte for byte; the other 76 differ only in the stamp, `at`, `seconds` and the predictions' hash, which
  covers the stamp (`predictions.sha256`, each `predictions_sha256`, and the short hash in the "registered" line of
  stages 2 to 5's `predict.jsonl`).
- `results/bench/`: `bazel-bin/classspec/classspec_cli results/bench`. Each of the 10 files byte for byte with the
  stamp swapped. The table printed the same scores (1.140, 1.000, 0.945 and seven 0).
- `results/micro-inverter/scorecard.json`: `bazel-bin/classspec/scorecard results/micro-inverter`. It differs in its
  own stamp, in the stamps it copies of each design and of the stages, and in the stages' `seconds` and
  `predictions_sha256`. `--check` passes, and `bazel-bin/loopcheck/loopcheck` and `--check` say both gates hold.

What changed in every stamp: it gains `profile` (bc-hydro), `inputs` (each file read for it, by full sha256) and
`proved` (each grader of that kind of run, and its state); `bench` went from 183 to 170 files of graders (15 `.py`
files out of the list, `engine/adapters/*` and `engine/engine.json` in), with a new hash; `pool` and `weights` have new
hashes, because the notes in `bench/faults/*.json` and `bench/weights.json` now name the Rattle; and so `id` is new.
`specification`, `specification_files`, `limits` and `tests` are as they were. No figure, verdict or score changed.

#### The calls made, and why

- **`//engine:score` is a new binary, not a flag of `grade`.** `ask` and the README run score.py's command line, and
  `score.json` without `grade.json`; one more front door over the same `grade::hand_in` keeps both command lines as
  they were. A hand-in's grade now prints score.py's last line, and each circuit station's seconds, so the two
  printouts are the same.
- **The engine's plain solver removes each answer file once it is read.** score.py removed `OUT/decks/*.raw` after
  each score; the engine left some 35 files of several MB each. With `$KIRCHHOFF_SPICE_CACHE` set the answers are kept
  in the cache, as before.
- **`ask`'s scorer is `bazel-bin/engine/score`**, run directly; `BENCH_SCORE` still names another. The command line and
  `score.json` are score.py's, so nothing else in `ask/` changed.
- **The facts check is its own package, `once/`, with its table as JSON** (`once/once.json`, made from bench/test.py's
  `ONCE`). It runs `git ls-files` through `//run`, reads every tracked file but results, fixtures, frozen copies and
  prose, and fails with the Python's words. It leaves out its own table. One pattern changed form, as pyre has no back
  references: `(['"])loss\1` is `(?:'loss'|"loss")`.
- **pyre skips a start that can't match the first character** (`first_taken`). The check took 28 s; it takes 6.
- **A live test can run in the tree** (`live.bzl`, `tree = True`): it finds the repository through `live.bzl`'s own
  link in the runfiles, runs there with `$KIRCHHOFF_ROOT` set, and is tagged `local` and `external`, so Bazel runs it
  every time and never caches it. The facts check and the scorecard's check need every tracked file and `results/`,
  which `data` can't list.
- **`scorecard --check` compares bytes**, where the Python compared values. A file the program wrote is its own text,
  so bytes are the closer test.
- **The stages' stamp has the engine's eleven fields** (`place/src/common.rs`). Its `inputs` are the files read for
  the stamp and the set-up, in the order read, not every file a stage reads later: the stamp goes on every line, so it
  is made before the stage runs. Its `profile` is the specification's default, or `none: why` when the specification
  can't be read, so a stage still runs. Its `proved` lists the graders whose `in` has `stages` in `engine/engine.json`;
  `place`, `lifecycle`, `lifecycle/judge`, `draw`, `pyjson`, `clock` and `//place:stages` were added there.
- **The graders' list gains `engine/adapters/*` and `engine/engine.json`**, as `engine/README.md` asked once the Python
  went: the hash no longer has to equal the Python's.
- **The faults' `run` went without a twin.** It had not worked since `bench/stations.py` lost `SHARES` (29273fd), so
  nothing that worked was lost. `//faults:cli run` says it is not ported; a `run` over `//engine:grade` is the next step.
- **`bench/spec.py` and `bench/small.py` stay** while the full run's Python imports them (above). They went with it,
  later the same day.

### Goldens and trials: retired on 21 December

Eight files went: `spoil/make_goldens.py`; the stand-in check in `spoil/check/` (`run.sh`, `make_fixture.py`,
`compare.py`, and the stand-in `twin` and `docker`, which are Python scripts too); `control/trials/seven.py`; and
`example/switched_load.py`. Nothing of this group stays in Python.

Each was run on this tree (73563f0) before it went, the Python under CPython 3.11.3 with numpy 2.4.1:

| Python | What stands in its place | Shown equal on |
| --- | --- | --- |
| `spoil/make_goldens.py` | `spoil/core/src/golden.rs`, kept as data | run once more, it wrote golden.rs byte for byte as committed, where it was first written at 5fc5f8e. `//spoil/core:spoil_core_test` passes on it |
| `spoil/check/` | nothing: it compared `//spoil:spoil` with tests/stations.py | run once more, on a fixture made from the twin's run of 19 December: each of the four groups printed and ended alike in both, and gave the stand-ins the same words and files (20, 18, 12 and 22 calls), but the three noise cases, whose draws are not numpy's, as before. Neither wrote to stderr or left a spoiled folder |
| `control/trials/seven.py` | `//control/trials:seven` (`control/trials/seven.rs`) | the same lines and exit status, byte for byte: the three sets it tries with no limits given, twelve other sets of six limits (each 0 to 6, zeros included), and three words, which give the three sets. A word that isn't a whole number ends with Python's last line (`ValueError: invalid literal for int() with base 10: 'x'`) and 1 |
| `example/switched_load.py` | `//example:switched_load` (`example/switched_load.rs`), and its test `//example:switched_load_test` | through a recorder in the server's place, with the same log's path: the 70 requests, the 69 answers, the 79 lines printed, the log, the picture and the three KiCad files, byte for byte. The Python's 65 calls before `check`, `view` and `release` are `server_tests/given/example.json`'s, by value and by Python type. With a server that stops at once, a log that can't be written, and a server that refuses the first track: the same lines, the same last line on stderr, and 1 |

The callers switched:

- `tests/kicad.py` imported `draw` from `example/switched_load.py`. It now reads the calls from
  `server_tests/given/example.json`. Its `draw` makes the same calls as the old one, with the same Python types, alone
  and through its `vary` at ten seeds, with and without refused moves, and leaves the random generator in the same
  state. `python3 tests/kicad.py bazel-bin/server/server 2` printed the same lines before and after.
- `README.md` ("Use it"): the example's command is the Rattle binary, and its test.
- `control/README.md`: the trial's paragraph names `trials/seven.rs` and its command.
- `spoil/README.md`: where the goldens came from, that they now stand as data, and the stand-in check's last run.
- `server_tests/README.md`, `server_tests/data.rs` and the note in `server_tests/tries/score/score.json`:
  `//example:switched_load` and `tests/kicad.py` read the example of record, and only `tests/kicad.py` uses
  `tests/client.py`.

No BUILD file, JSON plan or other program ran these files.

Left as they are:

- `control/README.md`'s table of two faults says they were checked "by `faults.py`, beside `seven.py`". The table is
  outside the trial's paragraph, which is all of `control/README.md` this work could touch, and branch `hq-band`
  rewrites it. `faults.py` was never in the repository.
- The first lines of `spoil/core/src/golden.rs` and `spoil/core/src/tests.rs`, which say that make_goldens.py wrote the
  goldens. That is where they came from.
- `server_tests/README.md`'s records of what was compared with the Python on that day.
- `results/` and `runs/`, which this work didn't touch.

The calls made, and why:

- **The goldens keep the bytes the Python wrote**, their header too, so golden.rs is what make_goldens.py last wrote.
  spoil's README says they now stand as data, and that a change to one is made by hand, with its reason.
- **All of `spoil/check/` went, not only its two `.py` files.** `run.sh` called them, and the stand-in `twin` and
  `docker` are Python too. The check held spoil to tests/stations.py, which goes with the full run. A check of the
  adapter alone would need stand-ins in Rattle; spoil's README lists it under "Not done".
- **The trial counts the guard itself.** `seven.rs` steps `control::Guard::take`, which building `//control` proves to
  be `next`, where seven.py had a copy of `next`. Its `key` names every field of `Guard` in a pattern without `..`, so a
  field added to the guard stops the build there, instead of two states being taken for one. `allowed` stays a copy of
  the specification's, since `//control` doesn't export it; the theorems are asked with it, and the trial first asserts
  that the guard itself keeps them all.
- **The trial is proved safe**: it is in the Rust dialect and calls no foreign code, so its build proves it, in 19 s.
- **A limit has to fit the guard's field**, from 0 to 65,535, and to 4,294,967,295 for `wait`; any other is refused
  with a line and 1. Python took any whole number, ended with an AssertionError under 0, and would have run for hours
  on a large one.
- **The example reads its calls from `given/example.json`**, the example of record, instead of holding them in code.
  The calls are written once, and the server's tests, the example and `tests/kicad.py` draw the same board.
- **The example speaks through `//server_tests:pipe_client`**, the pipe test's client moved into a library of its own,
  so the requests are client.py's, byte for byte. The pipe test's requests, printout and logs were the same before and
  after the move. `//server:server` and `//server_tests:tries_data` are visible to `//example` now.
- **On a refused call the server has had the later calls too.** The `run` crate gives a program all its input at once.
  The example prints what client.py would, and ends as it did, but the server takes the later calls that it can: with
  the first track refused, the log held 64 lines where Python's held 57, and `view` drew the picture. The example of
  record refuses nothing, and its test fails on any refusal.
- **The example's test checks that every call is taken**, into the test's own folder. The board's bytes are the
  server's tests' to hold: they make the same calls.

When branch `hq-band` merges: it gives each band of the guard its own count, so `Guard` loses `near` and gains `low`,
`high`, `aside` and `sag`, and `allowed` gives `far` for a far reading. `seven.rs` then stops building at `key`, by
design. Name the new fields there, and make its `allowed` the specification's again. The trial then counts the guard
of 21 December, whose states are the product of five counts, so its table will not be the one in `control/README.md`,
which `hq-band` says is the guard of 20 December. That paragraph of the README is changed on both branches. Done on `hq-band` after it merged `whole-bench`: `key` names the five counts, `allowed` gives `far`, and the trial asks `EachTrips` as restated and `Stays` too. At far 3, near 6, above 4, aside 8, sag 2 and wait 5 the machine has 169 states and 198,744 copies; `control/README.md` gives the table.

### Full run: retired on 21 December

Sixteen files went: `tests/carry.py`, `keep.py`, `spice.py`, `stations.py`, `firmware.py`, `planted.py` and
`control.py`; `bench/compare.py`, `stations.py`, `deck.py`, `judge.py`, `solve.py`, `small.py` and `spec.py`; and
`firmware/build.py` and `release.py`. `bench/` and `firmware/` hold no Python now. One file of the group stays, `tests/spice_inside.py`
(below).

The full run: `bazel-bin/fullrun/carry bazel-bin/twin/twin out/full` on a6bcdcf, the tree merged with whole-bench at
4d30b5e (gap 28's guard, today's device, the firmware at 13,176 bytes). It took 59 minutes, with the machine's load
between 30 and 120 from other runs, and 40 of 41 stations passed. Hydro-Québec's full trip failed: the longest of 5,304
islands lived 1,586.7 ms, where 2,000 are allowed, but 4 of 516 runs on healthy mains were cut off (2 in "notches and
ringing", 2 in "as long as the profile's tables ask"), as whole-bench's run log says at 09e9ae9; branch `hq-jump` works on it. Two runs before it,
on 94bc019 and on b531751, went stale when whole-bench moved, and were deleted; their logs stayed in `out/`.

Every later step was then run twice on that run's output, once in Python and once in Rattle, one after the other.
The Python ran under CPython 3.11.3 with numpy 2.4.1, the Rattle as Bazel built it on the same tree.

| Python | Its twin | Shown equal on |
| --- | --- | --- |
| `tests/carry.py` | `//fullrun:carry` | the run itself was made once, by `carry`. Its plan is held to carry.py's commands, for the quick and the full run, by `//fullrun/core`'s golden tests, which pass on this tree. `fullrun/core/src/golden/run.json` now differs from `tests/run.json` only in `about` |
| `bench/stations.py`, `deck.py`, `judge.py`, `solve.py`, `small.py` | `//circuit_stations/cli:stations` (`small` from `gates/`) | the device file of the run: `stations --cache` solved its 64 decks in Docker; then the Python judged the same device with a stand-in `docker` that answered from that cache by the deck's sha256, and all 64 of its decks were there, so the decks were the same bytes. The 9 lines printed the same but the Python's seconds at each line's end; `stations.json` equal as parsed JSON, keys in order, with each station's `seconds` masked (the Rattle writes one line, the Python an indent of 1); both exit 0, nothing on stderr but the Rattle's line of decks not yet cached |
| `tests/keep.py` | `//fullrun:keep` | the run's folder, with each language's stations folder: the same 20 files byte for byte, the same line (44 stations with figures, 621 figures, failing trip-hydro-quebec), exit 0, nothing on stderr. Across the two stations folders only `findings.json`'s `seconds` differ |
| `tests/spice.py` | `//fullrun:spice` | a copy of the run's 6 decks each (5 of the circuit check, the heat's): the same lines but the seconds; the same answers but ngspice's `Date:` line, 12.6 GB of them, compared byte for byte after the header |
| `bench/compare.py` | `//compare:compare` | the run's circuit folder, each solving with Docker: `compare.cir` byte for byte; `compare.raw` the same but `Date:` (1,058,996,224 bytes after the header); the 12 lines the same; `compare.json` the same but `seconds`. Then each given the same `compare.raw`: the lines the same, and `compare.json` byte for byte |
| `tests/stations.py` | `//spoil:spoil` | each of the four groups, on its own copy of the run's folder (without ngspice's answers, but the circuit group's), with the real twin and Docker: the same lines (21, 19, 13 and 11) but the copy's folder in one line of the circuit group's, the same exit (1 for the schematic group, which misses the output diode the wrong way round in both; 0 for the others), nothing on stderr, and the copies left the same, file for file. The three noise cases draw other values, by design (`spoil/README.md`), and get the same verdicts |
| `tests/firmware.py` | `//firmware_planted` | four filters, one after another, with the real twin and rustc: `crystal` (3 cases, then a case whose text is no longer in the board stops both), `half a second` (a case no longer in the device stops both), `wait cut` (refused by the build in both) and `built at level 1` (a sound build through the firmware station and the quick trip, passed in both). The same lines, standard error and exit status, and the same files byte for byte: 28, 3, 15 and 26 |
| `tests/planted.py` | `//planted:proofs` | every case, with the real proof trials of `//board:board.dev` and `//circuit:circuit.dev`: the same 61 lines byte for byte (31 bugs, 13 harmless changes, 4 checkers too strict; 0 missed, 2 false alarms, score 0.846), nothing on stderr, exit 0 |
| `tests/control.py` | `//planted:control` | on a clean clone of a6bcdcf, with the real bazel, proofs, twin and stations: the code as it is, and two faults, one new with `control.mean` ("the mean of a block taken as a half-cycle", refused by `relay-quick`) and one that changes the specification too ("a far reading allowed as many as one under low", refused by the proof and by `relay-quick`). The same 4 lines byte for byte, nothing on stderr, exit 0; `control-planted.json`, `device.json`, the code as it is and the stations' findings byte for byte; the copies of the repository file for file, but Bazel's own links |
| `firmware/build.py` | `//firmware_build:build` | a build of today's firmware, each into the same folder in turn: the same 14 files byte for byte (`firmware.bin` of 13,176 bytes, `symbols.json`, `release.json`, the composed device and the sources), the same line, exit 0. Before the merges, on 94bc019, also an error path and a build at level s |
| `firmware/release.py` | `//firmware_build:release` (new) | both against the run's own record, each building twice with a library of its own, built afresh: the same line, `PASS` with the record's sha256 (54710bb0…), nothing on stderr, exit 0. On 94bc019, against the kept record: the same `PASS` line; and `-h`, no arguments and a missing record alike. The verdict's `FAIL` lines are tested on release.py's own answers (below) |
| `bench/spec.py` | `//spec:spec` | on a6bcdcf, byte for byte, output and error and exit status: `check`, `profiles`, `limits` for each of the four profiles and with none, `limits` of an unknown profile (1), `compose` with no paths (1), and `compose` of the device for each profile and none (the same line with the folder's name masked, the same file). Writing over a folder ends with 1 in both; the Python with a traceback, the Rattle with a line. Its help text differs, as `spec/README.md` says |

The masks, and no others: the seconds a step took (in printed lines and in `seconds`), ngspice's `Date:` line,
the scratch folder's name in a printed line, and the indent of `stations.json`.

#### The check ported

Only `firmware/release.py` had a check that no Rattle program made: the verdict on two builds and the record (`PASS`,
or `FAIL` with the sources that differ). It is `firmware_build::release::verdict`, tested by
`a_release_is_judged_as_release_py_judges_it` on release.py's own answers to 8 cases. The other Python checks already
had their twins' words: carry's verdict, keep's refusal of a path, the build's refusals, spoil's unknown edits,
firmware_planted's and planted's tallies. Faults planted in a scratch clone, `bazel test //firmware_build/core:all`:

- the check that two builds on this computer agree, taken out: the test failed (two builds that differ got `PASS`);
- `sources_that_differ` made to find no difference: the test failed (it named `main.rs` alone, where release.py names
  `main.rs`, `old.rs` and `wave.rs`).

Each passed again when the fault was taken out.

#### The callers switched

- `README.md`: the row of planted proof faults and its command run `//planted:proofs`.
- `bench/README.md`: the circuit stations alone are `bazel-bin/circuit_stations/cli/stations`; the table of files names
  `circuit.json` and `compare.json` where it named the `.py` files. No Python is left in `bench/`.
- `twin/README.md`: the full run is `//fullrun:carry`, the spoiled cases `//spoil`, the firmware's faults
  `//firmware_planted` and the control's `bazel-bin/planted/control`.
- `firmware/README.md`, `renode/README.md`, `renode/check.sh`, gap 23 in `GAPS.md` and the `how` of
  `requirements/micro-inverter.json`: `//firmware_build:build` and `:release`.
- `control/README.md`: the paragraph of planted faults names `//planted:control` and its command.
- `ENGINE.md`, `DATA-MODEL.md`, `GAPS.md`, `faults/README.md`, `family/README.md`, `gates/README.md` and
  `spec/README.md`: the Specification is `spec/`; the limits file's home is `//spec/pinned` alone; the recipe of
  `gates/tests/limits.json` says it stands as data, checked against `bazel-bin/spec/spec limits` (its 54 limits, value
  for value), and so does the file's own `about`; the gates' table of files lists the Rattle readers.
- The READMEs of the twins (`fullrun/`, `circuit_stations/`, `compare/`, `solver/`, `spoil/`, `firmware_build/`,
  `firmware_planted/`, `planted/`, `spec/`, `gates/`): the Python is retired, and what the twin was shown equal on.
- The `about` of `tests/run.json`, `spoiled.json`, `firmware-faults.json`, `proof-faults.json` and
  `control-faults.json`, of `bench/circuit.json`, `compare.json` and `board.json`, of `firmware/build.json` and of
  `family/pins.json`: the Rattle reads the file, and the Python did until 21 December.
- `engine/engine.json`: the graders lose `bench/*.py`, which matches no file now.
- `once/once.json`: the homes of "where the limits file is" lose `bench/spec.py`.
- `twin/src/main.rs` and `soc.rs`: the program's folder is what `//firmware_build:build` makes, in two comments and in
  the twin's message when the folder can't be read.

No BUILD file or test ran the Python.

#### What stays in Python, of this group

- `tests/spice_inside.py`: the half of //solver:docker that runs inside KiCad's image. It loads ngspice's library,
  `libngspice.so.0`, through Python's `ctypes`, since the image has no `ngspice` program; the image's own Python is
  what is there to load it. A Rattle program in its place would have to be built for the image's C library and load
  ngspice's at run time; none exists, so there is no twin to match. `engine/engine.json`'s `adapters.solver` names it.

#### Left as they are

- Comments in the Rattle code and BUILD files that say which Python a file was ported from, and the `sources` of the
  JSON files: that is where they came from.
- The goldens that hold the Python's own outputs (`fullrun/core/src/golden/`, `planted/core/src/golden/`,
  `spoil/core/src/golden.rs`, the frozen copies of `circuit.json`): data, as the earlier groups left theirs.
- The `about` of `devices/micro-inverter.json`, which names `bench/spec.py`: the device file is every station's input
  and the firmware's, so a change would come after the run that the comparisons rest on.
- The first comment of `firmware/src/main.rs`, which says `build.py` takes the control code from the crate: the file
  is a source of the image, and `release.json` holds each source's hash, so changing it changes the record.
- The program names in the usage lines of `//firmware_build:build` and `:release` when no name is given (`build.py`,
  `release.py`), as argparse printed them.
- Dated records: the notes in `DATA-MODEL.md`, the runs that `control/README.md` records, the renames in `STATIONS.md`,
  each README's paragraphs of what was checked on which day, `results/` and `runs/`.

#### The calls made, and why

- **The run that counts is the one on a6bcdcf.** Two runs before it, on 94bc019 and on b531751, went stale as
  whole-bench moved (today's device, then gap 28's guard). Their folders were deleted, 12 GB each; their logs are in
  `out/`. Hydro-Québec's failure was left as it is, as asked: both languages were compared on it.
- **Every step ran one after the other, each language after the other**, from scripts in the session's scratchpad, not
  in the repository, writing there or in `out/`, never in `results/` or `runs/`.
- **The circuit stations were compared through a cache and a stand-in `docker`.** The Rattle solved each deck and kept
  the answer by the deck's sha256; the Python's stand-in answered from that cache, and logged each deck. A deck of the
  Python's that differed by one byte would have missed the cache; none did. So the decks were compared byte for byte,
  and the judging on the same answers, with ngspice run once instead of twice.
- **ngspice's answers were compared past their header, with `Date:` masked.** The date is ngspice's clock. The numbers
  after the header were compared byte for byte, 12.6 GB for spice and 1.06 GB for compare.
- **spoil's copies leave out ngspice's answers**, but the circuit group's, which spoils them in place: eight copies of
  12 GB would not fit.
- **control was compared on a clean clone of the same commit.** Both programs copy the repository they run in, and the
  worktree's `out/` held the 12 GB run. It ran on the code as it is and two of the 45 faults, since each case builds a
  twin in its own copy and runs the stations: one new with `control.mean`, and one that changes the specification
  too, so that both ways of refusing (a proof, a station) were taken.
- **firmware_planted on four filters**, not all 53 cases: each case builds the image and runs the firmware station and
  the trip, minutes to an hour each. The four take a fault caught by the station (`crystal`), a case that no longer
  fits (`half a second`), a fault refused by the build (`wait cut`) and a sound build at another level that runs both
  stations (`built at level 1`).
- **release was held to the full run's own record**, `out/full/firmware/release.json`, not to the kept
  `results/micro-inverter/release.json`: the kept record is of the firmware before gap 28's merge, and the kept results
  are remade after the merge.
- **release builds in its own process**, through the same `build` as the command line, where release.py started
  `python3 firmware/build.py` twice. A build that fails ends `release` with the build's own message and 1, where
  release.py ended with a traceback of `CalledProcessError`. The verdict's lines are release.py's.
- **The record's default is data**: `firmware/build.json`'s `release.record`, where release.py held the path in code.
- **release takes its temporary folder from //planted**, which already made one as Python's `tempfile` does, rather
  than a third copy of that code.
- **The chip's Rust library was copied** into this worktree's `out/rust-for-the-chip` from whole-bench's (built for the
  run of 49ec1ff), so the run didn't build it again. Both languages' builds read the same cache; release builds two of
  its own, afresh, in both.
- **`bench/*.py` leaves the graders' list**, as `stages/*.py` did: no file matches it.
- **The kept results were not made again.** The stamp hashes the graders: they lost bench's seven `.py` files, and
  `bench/board.json`, `bench/circuit.json`, `engine/engine.json` and `twin/src` changed. So the kept stamps are older
  than what they are made from, and `//classspec:scorecard_live_test` says so. The kept results are remade once this
  branch is merged.
- **`tests/spice_inside.py` stays** (above). It is not a twin of anything: it is the solver's half inside the image.
- **The copy of the plan in `fullrun/core/src/golden/run.json` stays.** It is the plan the golden test holds to
  carry.py's commands, as they were the day carry.py went; it differs from `tests/run.json` only in `about`.

### The class test: retired on 21 December

`tests/second-class/run.py` came with the class files (`classes/`), merged into whole-bench at 20:21 on 21 December,
after the rest of the Bench had left Python. It loads PLUGS's smart-plug draft over a folder of links to the repository
and says, step by step, what stops a class that is not the micro-inverter. Its twin is `//second_class`
(`second_class/main.rs`), which makes the links, folders and temporary folder through `//planted`'s adapters and starts
each program through `//run`.

It was shown equal on the tree of edaa3df: both ran all 15 steps with `--show`, and the 71 lines each printed are the
same once the temporary folder's name is masked. Both ended 0, "each step did what tests/second-class/steps.json says".
Then the Python went, and `DATA-MODEL.md`, `pin.json` and `steps.json` name `//second_class`.

Two things differ, and neither shows in a run that passes:

- **Each program starts through `env`**, which sets `KIRCHHOFF_ROOT` (and `PLUGS_REPOSITORY`, if it is not set), since
  `//run` passes this program's settings on as they are. A program that isn't there ends its step with `env`'s 127
  and shows as a step that stops, where the Python stopped with a traceback.
- **The lines of a step's words are split at line ends alone**, where Python's `splitlines` splits at a few more
  characters too, such as a form feed. No program here prints one.

## Where the retirement ends, 21 December

Every Bench caller runs the Rattle twin. What stays in Python is the four files named above, each for a reason:
KiCad's `pcbnew` (`tests/kicad.py`, `tests/kicad_read.py`), the MCP client that `tests/kicad.py` uses
(`tests/client.py`), and the solver's half inside KiCad's image (`tests/spice_inside.py`).

- **The full run on the final Bench** (af45f0b, with Hydro-Québec's trip fixed): `//fullrun:carry`, 41 of 41 stations
  pass in 63 minutes. The 0.16 s trip passes: the longest of 15,232 islands lived 78.4 ms, and 160 ms is allowed. The
  circuit stations all pass. `//keep` kept 44 stations with 621 figures, none failing. The stages, the class
  specification, the papers and the scorecard were made again from it.
- **The class files came after** (edaa3df). They changed how every program finds its class, and no figure of the
  micro-inverter: the class work made the kept results again and only hashes, stamps and the class line moved.
- **The planted firmware faults ran once more, all 53 in one run**, after the firmware-faults merge (4974a14): missed
  2 of 41, refused 3 of 12 sound changes, score 0.701. It is the kept `results/micro-inverter/firmware-planted.json`.
  The class files changed how `//firmware_planted` finds the class, and nothing it plants or reads.
  The case that no longer fitted in the comparison above (`half a second`) plants again: it and eight others were
  written for the device file before it was composed, and now hold the composed device's form (`tests/firmware-faults.json`).
- **Every check passes**: `bazel test //...`, the review gates (`//loopcheck`) and the class test (`//second_class`).
- **Three more Python files stand on Kirchhoff's main**, from work merged there beside this branch on 21 December:
  `home/run.py` (101 lines, the home station's runs through GridLAB-D), `scale/run.py` (160, the feeder's builds,
  checks and times on each machine) and `film/cuts/words.py` (57, a film's captions). Each says it is in Python because
  Rattle can't start a process; `//run` does that now. They come into this branch when it and main merge, and are not
  ported yet.

