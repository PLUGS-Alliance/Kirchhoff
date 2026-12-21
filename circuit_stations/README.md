# circuit_stations: the Bench's circuit stations, in Rattle

The stations that judge a design of the micro-inverter family in ngspice: each writes SPICE decks for the design and
its test rig, has a solver answer them, and judges the answers against limits. This crate does what three Python
modules of the Bench did, and gives the same answers (below). They were retired on 21 December 2026, with
`bench/solve.py` and `bench/small.py` (gates/), once this crate had matched them on a full run (`BENCH-IN-RATTLE.md`).
Their last version is in git's history.

| Python | Rattle | What it does |
|---|---|---|
| `bench/deck.py` (`write`, `Run`, `Deck`) | `src/deck.rs`, `src/design.rs` | Writes a deck: the design's power parts with their losses, the chip's sense dividers, the relays, the varistor and the rig (mains, plug, noise network, surge generator, the short or the open part). |
| `bench/judge.py` | `src/judge.rs` | Reads ngspice's answer: power, losses (with Steinmetz's core loss), distortion, what each part has to stand, radio noise and the limit line. |
| `bench/stations.py` | `src/stations.rs`, `src/station.rs` | The stations: `loads`, `surge`, `closing`, `weld`, `sensing`, `unplugged`, `noise`, and for a whole device file `small` (gates/) and `broken`. |
| `bench/score.py` (`drained`, `heat`), retired on 21 December 2026 | `src/stations.rs` (`stage`), `src/heat.rs` | The stage's check and the heat estimate that score.py added for a hand-in, as the engine's score does now. |
| numpy, Python's `round` and `format` | `src/numpy.rs`, `src/pyfmt.rs`, //fft | What the judges need of them, in the same order of operations. |

The crate reads and writes nothing. Its caller gives it the design, the facts, the limits and a solver:

- **Facts** (`src/facts.rs`): `bench/circuit.json` (the mains, the rig, the solver's settings, the figures a sheet may
  lack, what each station runs, the heat estimate's figures), `bench/family.json` (the nets' roles), `bench/kinds.json`
  (which pins carry the main current) and `bench/board.json`. The Python read the same files.
- **Limits**: the `Limits` port, `limit(key)` in SI units and `table(key)` as written. The engine's adapter reads them
  through the Specification port under the run's profile; the `stations` program through spec_pinned.
- **Solver**: //solver's port. Decks go in by name and text; answers come back by name.

`cli/` is the `stations` program, bench/stations.py's command line:

```sh
bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 //circuit_stations/cli:stations
bazel-bin/circuit_stations/cli/stations DEVICE.json OUT [--only loads,surge,...] [--workers 4] [--profile NAME] \
    [--score] [--cache DIR] [--no-solve] [--root DIR]
```

`--score` adds the stage's check first and the heat station last, as the engine's score does for a hand-in (and bench/score.py did). `--cache` keeps
each answer by the sha256 of its deck; `--no-solve` gives a deck that is not there no answer.

## Methods and sources

- SPICE: L. W. Nagel, *SPICE2: A computer program to simulate semiconductor circuits*, ERL Memo M520, UC Berkeley,
  1975. ngspice solves the decks (//solver).
- The transform: Cooley and Tukey, 1965 (//fft).
- Core loss: C. P. Steinmetz, "On the law of hysteresis", AIEE Transactions 9 (1892): loss ∝ B^k.
- The fuse's track: Onderdonk's equation for the fusing of copper, with IPC-2221's width for the fuse's rating.
- The surge: IEC 61000-4-5's combination wave (1.2/50 µs, 8/20 µs), up to category B's 6 kV and 3 kA.
- Radio noise: CISPR 16-1-1's 9 kHz bandwidth at the mains, with a peak reading, never under the quasi-peak; the
  class B limit line comes from the specification's table `noise_line`.
- The weighted efficiency: California's weights, from the specification's table `efficiency_weights`.
- numpy 2.3.3: `sum` and `mean` add pairwise as numpy does (all of a contiguous array, no block of 8,192 at the top),
  `trapezoid`, `interp` (its binary search with a guess), `linspace`, `arange`, `searchsorted`, `maximum.reduceat` and
  `rfft` scaling as its complex division does it (Smith's method). Python's `round` is correctly rounded with ties to
  even; `%g`, `{:.Nf}` and `{:.N%}` are formatted from one correctly rounded figure, never rounded twice.

## Proved

`src/verdict.rt`: a station's verdict is pass exactly when every one of its findings holds
(`ensures result ≡ all_hold holds`), so a station's verdict comes from its findings and from nothing else. A finding
holds when its value keeps to its limit on the side it names, and its limit comes through the `Limits` port. The rest of
the crate is checked (memory-safe, no overflow), not proved.

## Equal to the Python

Every station gives the findings, figures and words that the Python gives, on the same ngspice answers. Checked with a
scratch harness outside the repository: each design's decks were solved once by the Python Bench (ngspice in KiCad's
image, 4 workers), the answers kept by each deck's sha256, and both languages judged from them. For each design,
each station was compared as parsed JSON: the same keys in the same order, the same texts, the same kind of number (whole
or not), and numbers within 1e-9 of each other, relatively.

| Design | Stations compared | Differences | Largest relative gap |
|---|---|---|---|
| bench/reference.json | stage, loads, surge, closing, weld, sensing, unplugged, noise, heat | 0 | 0 |
| devices/micro-inverter.json (its rules gone to requirements/limits/) | the same, and small and broken | 0 | 0 |
| results/bench/: 9 hand-ins (Fable 5.2, Haiku 5.5, Opus 5.5 and Sonnet 5.5, rounds 1 and 3; last-night) | as the reference | 0 | 0 |

The heat estimate's temperatures and the weighted efficiency were compared too, and are equal on every design. No deck
missed the cache, so the Rattle decks are the Python's byte for byte. The numbers are equal to the last bit: the
largest gap is 0, not merely under 1e-9. Through the engine, the reference's grade has the same stations as Python's, the
trip station included (the twin told the same device, byte for byte).

**Which Python.** The Bench's Python is the one the repository's folder runs, 3.11.3. Python 3.12 made `sum()` of
floats compensated (Neumaier); bench/score.py's heat estimate added the parts' losses with `sum()`, so under 3.12 or later
a temperature could move in its last bit (3e-16, relatively). The Rattle adds one after another, as 3.11 does.

**Again on 21 December 2026, before the Python went**, on the tree of that day's full run (a6bcdcf):
`stations devices/micro-inverter.json OUT --cache CACHE` solved the device's 64 decks in Docker, and then
bench/stations.py judged the same device with a stand-in for `docker` that answered each deck from that cache by its
sha256. All 64 of the Python's decks were there, so the decks were the same bytes. The nine stations (`small` and
`broken` among them) printed the same lines, but that the Python ends each with the station's seconds. stations.json
was the same as parsed JSON, keys in their order, with each station's `seconds` masked; the Rattle writes it on one
line, the Python with an indent of 1.

In the repository, `golden/` keeps the whole device file judged with a solver that answers nothing, beside what the
Python gave it the same way: the 56 decks' names and sha256 (`decks.json`) and the 10 stations (`stations.json`); and
checks that each deck names only nodes of the design's nets and parts, or of the rig.

```sh
bazel test --disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 //circuit_stations:all
```

## Tactical calls

- **The name.** `circuit_stations`: what it holds. The Python called a station a *room* until 21 December 2026; since
  then both languages, the JSON's key and the kept results say `station`.
- **A Limits port of its own.** spec_core's `Specification` trait has no table, and spec/ is not to change, so the crate
  asks for `limit` and `table` only. The engine's Specification port gained `table`; its adapter reads
  `requirements/limits/CLASS.json`'s tables as bench/spec.py's `T` does.
- **Bit for bit, not near.** The judges add, interpolate and transform in numpy's order, and round and format as Python
  does. A finding's `holds` is judged before its value is rounded, as in Python. A tolerance would have hidden a
  verdict that flips at its limit.
- **Python's number kinds kept.** A limit from a JSON table that is a whole number stays whole (`Num`), so `"limit":
  4000` stays 4000 and not 4000.0.
- **Python's faults kept.** A station's error carries the name of the exception Python would raise. A run with no answer,
  a ValueError or an ArithmeticError fails the station with "no answer: ...", as stations.py's `judge` catches them; any other
  stops the run, as in Python.
- **Stage and heat here.** They read the same design and facts as the stations, and the heat estimate reads the loads'
  losses, so they sit beside them. The trip station is the twin's, so it went to the engine (engine/src/stations.rs).
- **Facts moved out of the Python.** The heat estimate's figures (the box's and each kind's spread, the margin, the
  board's watts, the ceilings, the plain parts' limits) left bench/score.py for bench/circuit.json's `heat`; the second
  board's mark is bench/family.json's; the full load's key (`"1.00"`) is the last share of `stations.loads.shares`, in
  stations.py and score.py. The moved Python gives the same stations, efficiency and temperatures as before (checked on all
  11 designs, from the same answers).
- **What stays in code.** The rig's node names (`mains`, `plug_l`, `gen_a`, ...) are the deck's own, not the design's,
  and stay in deck.py and deck.rs alike; the equations' constants (Onderdonk's 1083, 234 and 33; IPC-2221's 0.048, 0.44
  and 0.725) stay beside their sources.
- **The solver's settings** are engine/engine.json's `adapters.solver` (the image, the folder, the script), which the
  `stations` program reads too.

## Not done yet

- The contract that a deck names only the design's parts and nets is a test on the golden device (`golden/`), not a
  proof. A part's own nodes are told by their prefix, which a part named as another's prefix would pass.
- Only the verdict is proved. Nothing proves a judge's arithmetic; the equivalence runs stand for it.
- The stamp's grader list is engine/engine.json `stamp.graders` alone since stages/common.py was retired (21 December
  2026), and it hashes circuit_stations/, fft/ and solver/. The facts files that the stations read are in each stamp,
  as inputs.
- `small` and `broken` run for a whole device file only, as in Python; the engine runs a device through the twin.
- A run holds every answer of a station in memory at once, as the Python does; `broken` on a whole device file takes
  some gigabytes.
