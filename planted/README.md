# planted

Two Rattle programs that do what `tests/control.py` and `tests/planted.py` did. They take the same command lines, print the same lines, write the same files and exit with the same codes. Both Python scripts were retired on 21 December 2026, once these had matched them on the real proofs and stations (below, and `BENCH-IN-RATTLE.md`). Their last version is in git's history.

| Rattle | Python, until 21 December 2026 | What it does |
|---|---|---|
| `bazel run //planted:control -- OUT [PART ...]` | `python3 tests/control.py OUT [PART ...]` | Plants faults in the control code, one at a time, in a copy of the repository in OUT. Then it checks whether a proof or a station refuses each one. It writes `OUT/control-planted.json`. |
| `bazel run //planted:proofs` | `python3 tests/planted.py` | Changes one thing at a time in a copy of the proved crates. Then it checks whether Rattle refuses the right changes. First run `bazel build //board:board.dev //circuit:circuit.dev`. |

Outside `bazel run`, run `bazel-bin/planted/control` and `bazel-bin/planted/proofs` in the repository, or anywhere with `KIRCHHOFF_ROOT` set. `control` starts `bazel` as `BAZEL` names it, with `BAZEL_FLAGS` after the command, as the Python did.

The crate has three parts:

- `planted/core` (`//planted/core:planted_core`). This is the pure part. It reads no file and starts no program.
  - `plan.rs` reads the two plans.
  - `judge.rs` is `judge` of planted.py.
  - `finding.rs` is how control.py reads the words of a proof and the findings of a station, held against the known findings of the code as it is.
  - `report.rs` makes the printed lines, `control-planted.json` and the score.
  - `ask.rt` and `tally.rt` are proved.
- `planted/src/lib.rs` handles files and programs the way `shutil`, `os`, `tempfile` and `subprocess` do:
  - `copytree` with `ignore_patterns`
  - links and modes
  - the temporary folder and its removal
  - starting a program through //run
- `planted/bin/control.rs` and `planted/bin/proofs.rs` are the two adapters. They are not proved (`proved = False`), because //run calls C.

## The facts that moved to data

Each fact that the scripts held as literals is now in a data file. The Python scripts and the Rattle programs read the same file.

`tests/control-faults.json`, read by //planted:control (and by tests/control.py until 21 December 2026):

- `stations`: the 6 quick stations, in order.
- `cases`: 39 changes, 33 faulty and 6 sound. Each case is `{name, faulty, edits: [[file, old, new]]}`. The faulty cases are tried first, then the sound ones, each group in file order. That is the order of `FAULTS` and `SOUND`.
- `leave_out`: what the copy of the repository leaves out (`.git`, `bazel-*`, `results`, `runs`, `bench`).
- `crate`, `folders` and `plain`: the crate whose files the cases change (`control`), its folders that are put back
  before each case (`src` and `specs`), and the folder of a file named without a folder (`src`). A file named with its
  folder, such as `specs/Lib.antt`, is in the crate's folder: a fault that changes the specification and the code
  alike.
- `design`: the device composed with the specification for the stations (`devices/micro-inverter.json`).
- `proof` and `build`: the words given to `bazel` to try the changed crate's proofs and to build the twin.
  The first word is the command. As in the Python, the program is the one `BAZEL` names (`bazel` if none), and
  `BAZEL_FLAGS`, split at white space, comes after the command.
- `twin`: where the built twin is in the copy.
- `build_edit`: the edit to `twin/BUILD.bazel` that builds the copy's twin without proofs.
- `proof_error`: how a line of the proof's output that refuses starts (`error`).
- `finding.starts`: how a finding of a station starts (`FAILS`, `fault:`, `twin:`).
- `finding.figure.before` and `finding.figure.after`: the figure stands between these two, with a unit before `after`.
- `finding.worse`: 1.25. A finding that the code as it is already has counts against a change only if its figure is worse by more than this factor.

`tests/proof-faults.json`, read by //planted:proofs (and by tests/planted.py until 21 December 2026):

- `crates`: `board`, `circuit`, in order.
- `sets`: three sets with their titles. Each change is `{crate, file, name, old, new}`.
  - `counts` says how a refusal in the set counts: `missed` for the 31 bugs, `false alarm` for the 13 harmless changes, `nothing` for the 4 checkers that are too strict.

Both Python scripts were changed to read these files and nothing else changed:

- Before the literals were deleted, the loaded lists were compared to the old literals in Python, and they were equal. The compiled figure pattern also gave the same matches on 11 test lines.
- Each script was run with the stand-ins below, before and after the change. Stdout, stderr, the calls in order, `control-planted.json`, `device.json` and `as-it-is` were the same.

What stays as code, and why:

- The shape of a figure (`[0-9.]+`, a space, a unit).
- The kind of a finding (the text before the first `:`, without digits or dots).
- The fallback `it stopped`.
- The two patterns that `judge` reads in Rattle's output.
- The layout of the `.dev` runfiles.
- The printed lines and the shape of the JSON.

These are how the programs read and print, not facts about the device or the tests. As data they would make the data file a second program.

## Tactical calls and why

- **`env` for `RATTLE_DEV_STATE`.** //run starts a program with this program's own environment and cannot change it. So //planted:proofs starts `env RATTLE_DEV_STATE=INTO/state bash ../trial` in `INTO/_main`, as //firmware_build does. The trial sees the same environment as with Python's `env=dict(os.environ, ...)`.
- **The root comes from `spec_pinned::root()`.** Its order is `KIRCHHOFF_ROOT`, then `BUILD_WORKSPACE_DIRECTORY`, then the first folder upward that holds `requirements/specification.json`. The Python takes its root from its own file's place. A Rattle binary has no such place under `bazel-bin`.
- **A relative OUT is read from the folder where `bazel run` was called** (`BUILD_WORKING_DIRECTORY`), as //engine does. Python reads it from its working folder, which is the same folder.
- **`device.json` uses //spec/pinned and //spec/core** (`load`, `compose`, `python::dumps`), not bench/spec.py. A design that has `rules` is written as it is, as `composed_data` does. Both look for PLUGS's repository in `PLUGS_REPOSITORY`, then beside the root, then beside the root's parent.
- **`\d` is read as the digits 0 to 9.** Python's `re` also takes the digits of other scripts. No compiler here prints those.
- **The judge reads the patterns by hand, with no regular-expression crate.** Each pattern is tried at the start of each line, and the next search starts after the end of the last match, as `re.findall` with `re.M` does:
  - `` [^`]+ `` may run over new lines.
  - `\S+?` stops at the first `:` followed by a digit.
  - `\S` uses Python's `isspace`.
- **The figure is read with the regular expression's backtracking.** The first place where `before`, a number, a space, a unit and `after` all fit is the match. A figure that `float()` refuses (for example `1.2.3`) stops the program with Python's `ValueError` line.
- **The stations of a faulty change stop at the first refusal through the proved `ask_next`.** Python does this with `break`. The tallies come from the proved `tally` functions.
- **The plans are read whole at the start.** A plan with a malformed case, such as an edit without three parts, is refused before any trial. Python would stop when it reached that case.
- **Where Python stops with a traceback, Rattle prints only its last line**, for example `FileExistsError: ...` when OUT/rattle is a link to nothing. Both exit with 1.
- **`planted::real` removes a second leading slash from a resolved path.** `pypath::resolve` gave one when this crate was written; pypath's `join` now gives one slash, as pathlib does (commit 9a63562), so the step no longer changes a path. It stays as a guard.
- **The temporary folder** is `$TMPDIR` or `/tmp`, then `tmp` and 8 random characters from `[a-z0-9_]`, with mode 0700. It is removed on every way out, and each folder in it is made writable first, as `TemporaryDirectory` does. Links are removed and never followed.
- **Copies follow links and keep each file's and folder's mode**, as `copytree` and `copy2` do. They do not keep times, because nothing reads them.

## What is proved

These are proved in AnTT (`specs/Lib.antt`, `proofs/`), and the build gives the verdict:

- `ask::ask_next(faulty, refused)` is `specs.asks`. A faulty change asks the next station only if no station before it refused the change. A sound change asks every station.
- `tally::faulty`, `sound`, `missed` and `alarms` each return exactly their rule's picks from the cases, in order, by a loop invariant.
- `missed` returns no more cases than `faulty` (the clause `fewer`). `alarms` returns no more than `sound` (the clause `fewer`).
- `faulty-or-sound` (`proofs/Count.antt`): the faulty cases and the sound cases together are all the cases.

## What is only checked

The judge, the figure, the kind, the lines that tell why, the refusal against the known findings, the plan readers, the printed lines, the JSON and the score are checked by `#[test]`s in `planted/core/src/tests.rs`. These are the checks:

- Answers made by the Python functions themselves on the same words: 14 trial outputs, 15 figure lines, 17 kind lines, 5 station outputs and a run of 7 stations.
- Golden files in `planted/core/src/golden/`: the stdout and `control-planted.json` of tests/control.py, and the stdout of tests/planted.py, from their runs with the stand-ins. The tests read these files back through the core and get the same text.

The adapters were checked against the Python with stand-ins only. No real bazel build of a copy and no real proof trial was run, because other work held the machine (load 80 to 90). The stand-ins and the comparison scripts are in the session's scratchpad, not in the repository:

- A stand-in `bazel`, first on `PATH`. It logs its words and folder, answers `run` by a fixed rule from the control sources, refuses a build if the copy's twin BUILD file lacks `proved = False` or if a chosen text is in the sources, and puts a stand-in twin at `bazel-bin/twin/twin`.
- A stand-in twin. It logs itself and fails some stations by a fixed rule from the sources, with figures, plain lines, `\r\n` and silent stops.
- A fake root for tests/planted.py with read-only sources and a stand-in trial in `bazel-bin/{board,circuit}/*.dev(.runfiles)`. The trial answers passes, no proof, proof fails or BROKEN by a fixed rule from the file it reads.
- Small fake roots, about 1 MB. The Python ran from a copy of its script in its fake root, because it copies the folder its script is in. The Rattle program got the same root through `KIRCHHOFF_ROOT`.

| What was compared | control | proofs |
|---|---|---|
| stdout, stderr and exit code | same | same |
| calls (program, words, folder, `RATTLE_DEV_STATE`), in order and as sets, with folders as names | same, 259 calls | same, 50 calls |
| `control-planted.json` | same | — |
| `device.json` | same, with `PLUGS_REPOSITORY` named for both | — |
| `as-it-is` and the repository copy: files, modes and kinds | same. The only difference is the Python's own `tests/control.py` in its fake root. | — |
| what each trial sees in its copy: files copied, modes, toolchain folders linked and where | — | same at all 50 trials |
| error paths: a text that stands there more than once, a build that fails, no case chosen, a crate that fails as it is, a line that is there more than once | same | same |

Timing with the stand-ins was the same within the noise, for example 4.1 s and 6.0 s for Python against 4.5 s and 5.7 s for Rattle on the same cases. This held once both found the same `python3` first on `PATH`. Through the pyenv shim, every start of a stand-in costs about 0.2 s more.

## Against the real proofs and stations, 21 December 2026

Before the Python went, both programs ran on the tree of that day's full run (a6bcdcf), one after the other.

- `proofs` and tests/planted.py, every case, with the real proof trials of `//board:board.dev` and
  `//circuit:circuit.dev`: the same 61 lines byte for byte (31 bugs, 13 harmless changes, 4 checkers too strict; 0
  missed, 2 false alarms, score 0.846), nothing on stderr, exit 0. 6 min 53 s in Python, 11 min 38 s in Rattle, with
  the machine's load from other runs.
- `control` and tests/control.py, on a clean clone of the same commit (the worktree held a full run's 12 GB, which both
  would copy), with the real bazel, proofs, twin and stations, on the code as it is and two faults, one refused by a
  proof and a station ("a far reading allowed as many as one under low, in the specification too") and one by a
  station alone ("the mean of a block taken as a half-cycle"): the same 4 lines byte for byte, nothing on stderr, exit
  0; `control-planted.json`, `device.json`, `as-it-is/` and the stations' findings the same; the repository's copies
  the same file for file but Bazel's own links. 6 min 16 s in Python, 5 min 47 s in Rattle.

## What is not done

- The repository has no `bazel test` that runs the adapters with stand-ins. Such a test would need the stand-ins, which are Python and shell scripts, as test data.
- Not like Python:
  - Copies keep no times.
  - A copy stops at the first file it cannot read. Python's `copytree` copies what it can, then raises one `shutil.Error`.
  - A program that cannot be started gives one line, not Python's traceback.
- The adapters are not proved (`proved = False`, because //run calls C).
