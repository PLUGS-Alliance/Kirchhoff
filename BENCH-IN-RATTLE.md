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
| `bench/score.py` (the formula) | ~120 of 288 | completeness × the weighted geometric mean of five figures | **Rattle, proved** | the score is the formula; a gate fails to 0; it rises with each figure |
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
| `tests/carry.py`, `stations.py`, `keep.py`, `firmware.py`, `control.py`, `planted.py`, `spice.py`, `bench/compare.py`, `firmware/build.py` | `fullrun/`, `firmware_build/`, `firmware_planted/`, `planted/`, `spoil/`, `compare/`, `pypath/` | merged (3b3fb9f) | a quick run starts the same 44 twin, 3 rustc and 6 Docker calls and writes the same files, dates and seconds aside; keep on the full run of 49ec1ff gives the same files and lines (rechecked); the guard's two specification faults refused by proof in both | each profile's step runs exactly once; the run passes exactly when every code is 0; keep names exactly the failing stations |
| `materials/`, `bench/faults/`, `bench/test.py` | `checks/`, `faults/`, and `#[test]`s beside the crates they test | merged (b42dfa9) | the faults' 156 devices and refusals, prompts and kept files; the materials check on 152 devices; 13 of `bench/test.py`'s 14 tests and all 8 of `materials/test.py`'s, each shown to fail with its Python twin | each planted edit changes exactly what its row says; the check's word and list tests |
| `tests/refusals.py`, `tests/score.py` | `server_tests/`: in process on the server's own session, and the built server over its MCP pipe | merged; the server's session and the refused calls on branch `server-session` | 165 refusal checks, refusals.py's 55 servers' requests and answers and 2,878 boards equal to the Python; each recorded label worked out again; each of 19 planted faults fails both | a refused call leaves the server's own session unchanged and a call adds at most one line to its log; the score is score.py's formula and never above 1 |
| `tests/kicad.py`, `kicad_read.py`, `client.py` | stay Python | KiCad reads the released board only through its own Python module, `pcbnew`; a reader of our own would defeat the check | | |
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
| Stages | `stages/*.py` | `place/`, `lifecycle/`, `worlds/` | |
| Full run | `tests/carry.py`, `stations.py`, `keep.py`, `firmware.py`, `planted.py`, `spice*.py`, `bench/compare.py`, `bench/stations.py`, `deck.py`, `solve.py`, `judge.py`, `firmware/*.py` | `fullrun/`, `circuit_stations/`, `firmware_build/`, `firmware_planted/`, `compare/`, `spoil/` | the guard's band fix (`tests/control.py`) |
| Grading and tools | `bench/score.py`, `grade.py`, `ask.py`, `mcp.py`, `keep.py`, `spec.py`, `classspec.py`, `scorecard.py`, `stations_table.py`, `complete.py`, `small.py`, `family.py`, `faults/faults.py`, `review/check.py`, `runs/log.py` | `engine/`, `spec/`, `classspec/`, `gates/`, `family/`, `faults/`, tools | the gates' names from data |
| The Bench's tests | `bench/test.py` | `#[test]`s, and a Bazel test over the tree for facts written once | the gates' names from data |
| The server's tests | `tests/refusals.py`, `score.py`, `client.py`, `server_tests/write_tries.py` | `server_tests/` | the server's session in a library |
| Goldens and trials | `spoil/*.py`, `control/trials/seven.py`, `example/switched_load.py` | the goldens they made are kept as data; the trial in Rattle | |

What stays in Python, and why:

- `tests/kicad.py` and `tests/kicad_read.py`: KiCad's files are read only through KiCad's own Python module, `pcbnew`. Rattle can't load it.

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

