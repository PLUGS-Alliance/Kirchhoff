# runview: one run, one result

`runview` reads one run's folder and writes two files beside its request: `result.json`, every figure of the run in one
place, and `result.html`, one page that shows it. The page opens from a file, asks the network for nothing, and works on a
phone.

    bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //runview:runview_cli
    bazel-bin/runview/runview_cli runs/2026-12-21-reference            # writes result.json and result.html
    bazel-bin/runview/runview_cli runs/2026-12-21-reference --check    # says whether they are still what the inputs make
    bazel test --disk_cache=$HOME/.cache/kirchhoff-disk-cache //runview:test

Run it from the repository's root, or set `KIRCHHOFF_ROOT`. `--commit TEXT` puts a commit in the stamp.

## One command from a request to its page

    BAZEL=/path/to/bazel bazel-bin/runview/runview_cli run runs/2026-12-21-rerun            # the whole Bench, then the page
    BAZEL=/path/to/bazel bazel-bin/runview/runview_cli run runs/2026-12-21-rerun --quick    # the quick variants, as carry --quick
    BAZEL=/path/to/bazel bazel-bin/runview/runview_cli run runs/2026-12-21-rerun --fresh    # run again even if made.json matches

`run` builds the twin, `//fullrun:carry` and `//fullrun:keep`, then starts the steps that `src/plan.rs` makes from the
request and `runview.json`'s `run`:

1. `carry`: the twin through every station and profile, into `RUN/carried/`. Its code 1 is a verdict (a station
   failed), not a fault.
2. `keep`: the run put into `RUN/results/`, as `results/micro-inverter/` holds the Bench's own.
3. For each of the request's `rerun_traces`: the profile's worst island copied in, and the twin's `trip-island-trace`
   station on it, into `RUN/traces/<profile>/`.

Each step's words go to `RUN/logs/`. `RUN/made.json` then names the commit, the tree's key, quick or full, each step's
code and seconds, carry's last word, and the file each role now comes from. The page is made last, and every page made
later from the folder reads `made.json` too. A trace takes its words ("on the chip: the island lived 76 ms") from the
station's own line in the logs.

A full run took about 40 minutes on the workstation on 21 December 2026, most of it the chip's trips.

### Choices made here

- **It drives what exists.** The stations are `//fullrun`'s, the same programs the Bench's own full run uses; `run`
  adds only the order, the folders and the record.
- **A run writes only into its own folder.** The Bench's `results/` stay as the repository keeps them, so a run can
  never change another run's page.
- **The stages, the scorecard, the materials and the teardown are read, not run again.** Stage 1 reads the twin's
  results that the repository keeps (`results/micro-inverter/`), so running the stages here would mix two runs. The
  request's note says so, and the page's stamp shows each file's path: those made by the run say so.
- **A run is reused only at the same key.** The key is the sha256 of the commit's top entries, all but `runs/`. A tree
  with changes not committed outside `runs/` gets no key, so its run is never reused. This is coarser than a key per
  station, and never wrong: a station's inputs are spread over many folders, and a list of them kept by hand would
  drift.
- **It builds before it runs.** A binary older than its source would run old code under the new tree's key.
- **Each folder a run writes starts empty.** carry wants an empty folder, and nothing of an earlier run may stay in
  this one's results.

## A run's folder

`runs/<id>/request.json` says who asked, for what, and which files the run reads: the device, the stations, the sheet,
the findings, the verdicts, the scorecard, the materials, the firmware, the trip results, the circuit runs, the board's
log, the ten stages and the teardown. Each path is from the repository's root. `traces` lists the island traces that the
run keeps in its own `traces/` folder, each with the window of milliseconds to show and the parts and nets it stands on.

The folder holds facts and `runview` holds the methods, as `DATA-MODEL.md` asks. The same files make the same page, byte
for byte. The page's stamp names every file by its sha256.

## What the page shows

| Part | From | What a reader can do |
|---|---|---|
| Score | `stages.json` and `weights/2026-12-21.json` | See ½ A + ½ Q, the gate that failed and its findings, each stage's weight, S and points lost |
| Subsystems | `board.jsonl` and the sheet | Tap a part on the board, or a block, for what the stations found on it |
| Parts, nets | The device file | Search, and open a part or a net for its pins, block, mass, stream and findings |
| Tests | `findings.json`, `verdicts.txt`, `stations.json` | Open each run of each station, and each finding, for the parts and nets it stands on and the rows of the class it answers |
| Requirements | `scorecard.json` | See what judged each row: a finding, a design, or something left outside |
| Circularity | `materials.json` and the teardown | Where each gram goes, the steps, the swaps, critical minerals, worth |
| Firmware | `release.json`, `firmware.json`, `trip.json` | The image, the faults put in and how soon it let go, the stacks, the trip groups |
| Simulation | The traces and `circuit.json` | Volts, amperes and hertz from the switch opening to letting go, on the proved code and on the chip, and the ngspice runs |
| Stamp | Every input | Each file's sha256 and bytes |

## The score

Score = ½ A + ½ Q. A is 1 when no gate fails and 0 when one does. Q = Σ W_s S_s / Σ W_s over the ten stages, with W_s the
dollars a stage puts at stake (the weights of 21 December, from the plugs branch `bench-scoring-explainer`). A failed gate
caps the score at ½. Stage 1's S is the design's score against the reference (`results/bench/reference.json`); the twin's
own catch rate is shown beside it and never added.

## What is proved

| Piece | State |
|---|---|
| `src/` (the composite, the board, the traces, the bundle, the page) | Checked Rust: proved memory-safe and free of panics by `rattle` |
| `src/plan.rs` (the steps of `run`, which file stands for which role, when a run is reused) | Checked Rust, tested |
| `cli/main.rs` | Rust, built with `proved = False`: it reads and writes files, and starts programs through `//run` |
| `page/app.js`, `page/style.css`, `page/page.html` | JavaScript, CSS and HTML. The data reaches the page as JSON inside a script, guarded by `page_safe`, and the page sets it as text, never as HTML |

The 17 tests in `src/tests.rs` hold: a failed gate caps the score at ½; Q is the weighted mean and the points lost add up;
S is held between 0 and 1; a station's id finds its station and profile; a trace keeps its window and its last row; a page
with a hole missing is refused; the bundle never ends its script; a turned part swaps its sides; a sentence takes its
figures from the device file; a run carries, keeps, then traces each profile; a trace no rerun makes is refused; a
run is reused only at the same clean key; what a run made stands in for what the request names; the island station's
line for each side is found.

## Choices made here

- **One file, no server.** The page carries its data, its code and its font. It can be sent, kept with a run and opened
  years later. The cost is size: 650 KB for this run, most of it the four traces.
- **Traces are cut, not drawn whole.** A trace keeps the rows in its window and at most 1,200 of them, every k-th and the
  last. The note under each chart gives how many it kept of how many.
- **A part fails if a failing finding stands on it or on a net it touches.** The Hydro-Québec gate's findings stand on the
  net `LG`, so the board fills the four parts on that net: K1, F1, RV1 and R27.
- **The page reads what the stations wrote.** It does not run a station. A run that asks for fresh results runs them
  first (see the run lifecycle Doc), then `runview`.
