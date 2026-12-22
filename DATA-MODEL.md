# The data model under Kirchhoff and the Bench

David, 20 December 2026: "A modular platform that we have config files, we have specifications. We do not use hard-coded values that correspond to individual devices or to individual tests. The benches and what can be measured there and some of the properties those have probably at the end of the day as well are also most of it test files in the same way that ICs and other things that we're be loading into here would also have their own associated files."

This file sets that data model out. It applies to the Bench on `whole-bench`. It also applies to the simulators that the session "Whole-stack Rattle integration" is porting on `whole-stack`, so that both use one model. It is a draft, and the first Rattle ports are its first users.

## The rule

Code holds methods. Files hold facts. A grader, a builder or a simulator may hold an equation, an algorithm and the name of a kind, such as "a relay has two contact ends". It may not hold:

- a part's designator, a net's name, a pin of a chip,
- a limit, a weight, a test's duration or level,
- a figure of a part, a place or an instrument.

Each of those lives in one file, and the code reads it. A check enforces this in each grader crate (see "Checks" below).

## The architecture: ports and adapters

The core is pure: it composes a design with a specification, asks the stations, and scores. It reaches the world only through ports, which are interfaces. Adapters plug into the ports. This is the pattern A. Cockburn named "hexagonal architecture", or ports and adapters (2005).

| Port | What the core asks of it | Adapters today | Adapters planned |
| --- | --- | --- | --- |
| **Design** | a device file: parts, nets, figures | a file in `devices/`; a hand-in built by the family's builder | a board from the MCP server's log |
| **Specification** | a limit by key under a profile; the class's rows | the pinned PLUGS class file read through `git`, and `requirements/limits/` | a `limits` block in PLUGS's own class file |
| **Station** | run one test on a design, return findings | the twin's stations (Rattle); the Bench's Python stations | a lab's measured results, read from a file in the same shape |
| **Solver** | solve a circuit, a heat network, a feeder, a building | ngspice in Docker, started through `run` | the Rattle ports of ngspice, OpenModelica, OpenDSS and EnergyPlus from `whole-stack` |
| **Chip** | run the firmware's bytes | the STM32G431 model in `chip/` | Renode, if David says yes to its download |
| **Model** | ask a model for a design | `claude -p`, started through `run` | |
| **Draw** | random numbers from a seed | one generator, xoshiro256**, in Python and Rattle | |
| **Store** | write findings, scores, logs | files under `results/` and `runs/` | |
| **Front doors** | (these drive the core) | the command line; `//engine:mcp` (it took the place of `bench/mcp.py` on 21 December 2026) | the Rattle MCP server in `server/` |

A new device, test, utility or simulator is then a new file or a new adapter, never a change to the core.

## The entities

Every figure is written as `[value with its unit, mark, source]`: the mark is K known, E estimated or ? a guess, as in PLUGS's Atlas. Every file has `about` and `sources`. A score names each file it rests on by path and sha256.

| Entity | What it says | Where it lives today | Where it belongs |
| --- | --- | --- | --- |
| **Kind** | what a sort of part is, and which pins carry its main current | `bench/kinds.json`, and the pin names in `bench/deck.py`'s `ends` and `joins` | `catalogue/kinds.json`, with the power pins of each kind |
| **Part type** (an IC, a transistor, a capacitor) | its maker's number, pins with roles and limits, land, electrical model, heat, price, mass, materials, each figure with its source | split three ways: `types` in the device file, `bench/catalogue/parts.json`, `materials/parts.json` | one file per type: `catalogue/parts/<type>.json` |
| **Family** | the topology a design belongs to: the given nets, the given board, the rules a hand-in must keep | `bench/family.json`, `bench/brief.md` | `families/<family>.json`, and the brief written from it |
| **Design** (a device) | its parts, nets, the program's settings for each profile, the board, the case | `devices/micro-inverter.json`, which still mixes in other things (below) | `devices/<name>.json`, with the design and nothing else |
| **Class specification** | what PLUGS asks of a class of product: hard rows (H), merit rows (M), the common rows (C), settings by utility | PLUGS's repository, pinned in `requirements/specification.json` | the same, owned by PLUGS |
| **Limits** | our reading of the class as figures: each limit's key, value, mark, source and row | `requirements/limits/micro-inverter.json` | the same, until PLUGS's class file holds them |
| **Profile** | one utility's settings: the limits it changes, and which column of the class it reads | inside the limits file; the program's settings for it in the device file | the same |
| **Requirement row** | one row of the class, what checks it, and its state: checked, designed to, or left to a lab, a maker or a real unit | `requirements/micro-inverter.json` | the same |
| **Station** | one test: the standard's test it follows (standard and clause), its rig, what it measures, the limit keys it reads, the finding ids it gives | `bench/stations.json` for the twin; `stations` in `worlds/test.json` for stage 4 | `stations/<id>.json` |
| **Instrument** | one piece of a rig: what it measures, its range, its uncertainty and where that comes from | `rigs` in `worlds/test.json` | `instruments/<id>.json` |
| **Solver settings** | how a station runs its solver: steps, tolerances, which law of heat | `circuit` in the device file | inside each station's file |
| **Test conditions** | what the device is tested against: the panel, the mains' impedance, the motors in a house | `panel`, `mains`, `house` in the device file | `conditions/<id>.json`, which a station names |
| **Factory** | what a maker's line can do: rings, holes, tracks, gaps | `factory` in the device file | `factories/<id>.json` |
| **Place** | the inputs of stages 6 to 10: a house, a feeder, a city, a province, a country, each input with a range, a mark and a source | `places/<id>.json`, read by the Rattle crate `place/` | the same |
| **World** | the facts of stages 1 to 5, the made world a stage runs in: the sellers and their terms (supply), the line's defects, seconds and what each look sees (assembly), the rigs, stations and a sound unit's figures (test), the seconds of each action and the streams (teardown), and the scripted plans each stage grades beside a model's; each figure with its unit, mark and source | `worlds/<id>.json`, read by the Rattle crate `lifecycle/` (and `worlds/test.json`'s rigs and stations by `classspec/`'s stations table and by `stages/s04_test.py`, kept for `bench/stations_table.py`) | the same; sections move out as their entities get files of their own (`stations/`, `instruments/`, `factories/`) |
| **Pool** | the designs or units a stage judges, drawn from a seed | `stages/pool`, `results/stages/*/pool.jsonl` | the same, hashed in the stamp |
| **Weights** | how much each figure of merit counts in the index | `bench/weights.json` | the same, set by PLUGS |
| **Finding** | one station's result: a stable id such as `H11.blade_v`, the figure, the limit key, the verdict | twin output files; ids are the start of a sentence today | the same, with stable ids |
| **Score** | the version of the Bench, the gates, what the safety rows leave, the index, the figures, the completeness as information, and the stamp | `results/bench/`, `results/stages/` | the same |
| **Stamp** | the specification's pin, the limits file, the requirement rows, the graders (and which of them are proved), the pool, the weights, the profile | the engine's fields everywhere since 21 December 2026, with the profile, the inputs and the proofs: the engine for a grade, `classspec/` for the class specification and the scorecard, `place/src/common.rs` for the stages | the same |

## The device file, sorted

`devices/micro-inverter.json` has 25 sections. This is where each belongs:

| Section | Belongs to |
| --- | --- |
| `name`, `about`, `sources`, `rating`, `types`, `nets`, `parts`, `stage`, `filter`, `sense`, `chip`, `control`, `profiles` (the program's settings), `board`, `paths`, `levels`, `lands`, `case`, `box`, `tolerance` | the design. `types` moves to the catalogue and the design names each type |
| `rules`, `profiles.*.rules` | the specification: moving to `requirements/limits/` |
| `panel`, `mains`, `house` | test conditions |
| `circuit` | the solver settings of the circuit stations |
| `factory` | a factory |

## One model for both sessions

The Bench and the simulators meet at the **Solver** port. A Rattle simulator from `whole-stack` takes a design (or the part of it it solves), the solver settings and the test conditions in the shapes above, and returns its results in a file that a station reads. The station, not the simulator, holds the verdict, so a simulator holds no limit.

When both sessions agree on these shapes, they become Rattle types in one crate, `model/`, that every other crate depends on. Then the types are the schema, and a file that doesn't parse into them is refused.

## Checks

- **No literal of a device or a test in a grader.** A check lists every designator, net name, pin name and limit value in the data files and refuses a grader crate whose source contains one, outside its tests. It runs with the Bench's tests.
- **Every figure has a mark and a source.** `//checks:live_test` checks this for the materials today. The `model/` crate will check it for every file.
- **Every score has a full stamp.** `//loopcheck` does this today.
- **Every score names the outcome it serves.** `//outcomes` holds a row for each station, function, limit, weight and numbered rule, and for each instruction to an agent. A new one fails until its row says which outcome it serves, and a human habit is refused as a gate or a weight. The rule is in [`outcomes/README.md`](outcomes/README.md).
- **Each fact is written once.** `//once` checks the facts in "Facts written once" (`once/once.json`); it was bench/test.py's `each_fact_is_written_once` until 21 December 2026.

## Facts written once

Each fact below was written in two or more places until 21 December 2026 (the first twelve rows in the first pass, the last seven in the second, the same day). Now it is written in its home, and every reader reads it there; the Rattle crates read the file at run time, as they read the rest. `//once` (bench/test.py's `each_fact_is_written_once` until 21 December 2026) fails if one of them gets a copy outside its home again (results, prose and test fixtures may quote them). The names of this device that the gates wrote in their code have a table of their own below ("Names of this device in the gates").

| Fact | Home | Readers |
| --- | --- | --- |
| The files the stamp hashes as the graders | `engine/engine.json` `stamp.graders`, and `stamp.class_graders`: the keys of the class file whose files count too | the engine, `place/`, `classspec/` |
| Which way each figure is better | `engine/engine.json` `score.better` | the engine, `gates/` (by its command line), `classspec/` |
| The clamp of a ratio, the floor of the least margin, what the least margin leaves out, the digits of a score | `engine/engine.json` `score` | the engine, `gates/` (by its command line) |
| The bounds and digits of a ratio against the best so far | `bench/classspec.json` `against_best` | `classspec/`, `gates/`'s `best` |
| The bill's plain parts and winding, the board's mark, the parts counted more than once | `engine/engine.json` `bill` | the engine |
| The trip station's file names, words, counts of characters and "it said nothing" | `engine/engine.json` `adapters.trip` | the engine |
| How the twin is run and read | `engine/engine.json` `adapters.twin`, `design.device_has` | the engine |
| What belongs to one class: its stations, fact files, worlds, places, pools and results folders | `classes/CLASS.json` | `//classes`, for every program |
| The low line, as a share of the rated voltage | `bench/circuit.json` `stations.stage.low_mains` | `circuit_stations/`, `gates/` (by the engine and its command line), `classspec/` |
| The circuit stations, their order, and those for a whole device file | `bench/circuit.json` `run` | `circuit_stations/` (its judge, command line and golden test), the engine's circuit adapter |
| The folders of a class's pool | its class file, `classes/CLASS.json` `pool` | the engine, `place/` |
| The stamp's pool files, test rows, digits, and the fields every score's stamp must have | `engine/engine.json` `stamp` | the engine, `place/`, `loopcheck/` |
| Which file holds a class's weights, and which table in it | its class file's `files.weights`; `engine/engine.json` `score.weights_key` | the engine and its stamp, `place/`, `classspec/` |
| Where the limits file is, `requirements/limits/CLASS.json` | the Specification port: `//spec/pinned`'s `limits_path` (and `bench/spec.py`'s, its Python twin, until 21 December 2026) | `//spec/pinned` itself, `place/` (its binary asks the port and hands the path to the library's stamp), the engine's disk adapter |
| The trip time in the full run's headline ("0.16 s trip") | the limits file's `island` under its default profile; `tests/run.json` `carry.verdict.limit` names the key, and `headline` holds `{limit}` | `//fullrun:carry` |
| The charge a drive in the harder house starts with (it was `volts * 0.9` in `twin/src/rig.rs`) | `devices/micro-inverter.json` `house.drive_start`, 90 % of the mains' peak | the twin (`twin/src/plan.rs` into `DrivePlan.start`, used by `rig.rs`'s `rectified`) |
| The twin's program, and how much of what a station says is kept | `engine/engine.json` `adapters.twin.program` and `keep_said`, `adapters.trip.keep_said` | the engine, `ask/` |
| The highest and the lowest good mains and the wait after a fault (H10), in the control board's rules | the limits file's `high_voltage`, `low_voltage` and `wait`, through the Specification port under the run's profile | `gates/`'s `small.rs` and `trace.rs` (by `small::Mains::read` over the `Limits` port: its command line's `--limits`; `circuit_stations/`, which the engine gives its Specification port) |
| The mains' frequency in the control board's rules (the leak to the panel, a driver's half-cycle, how late a reading is) | `devices/micro-inverter.json` `rating.frequency` | `gates/src/small.rs` |
| The rules' figures in stage 8's words ("under 300 s (H10)", "over 20 % (H1)", "more than 20 % in 1 s") | the limits file's `wait`, `ramp` and `ramp_step`, and `places/city.json`'s `crowd_rule`, as the stage already read them for its verdicts | `place/src/s08.rs` |

### What changed in the outputs

Every output is the same as before, byte for byte, apart from these:

- **The viewer's stamp.** `viewer/build.py` and `viewer_build/` kept each file's sum under its name alone. The device file, its limits and its hints are all `micro-inverter.json`, so the last one read won and the device file's own sum was lost. Both now key each file by its path from the repository's root, and a file outside the repository by its name alone, so that no folder of the machine is on the page. The stamp leaves out the viewer's own files by their exact names, so the hints in `viewer/sheets/` are listed. The reference page's stamp went from `57c214e18c41` with 11 files to `4ec2a7b23ffc` with 13. Both builders still make the same page.
- **The stamps' hash of the graders, and so each stamp's `id`.** The graders' files changed, so their hash changed. Python and Rattle still give the same stamp. The results kept in `results/` were made before, so they carry the old hash until they are made again: bench/test.py's `the_scorecard_is_of_this_run` fails on that alone (`results/micro-inverter/scorecard.json`'s `stamp.bench` and `stamp.id`), and this work leaves `results/` as it is.

No two copies disagreed: every copy held the same value as its home.

In the second pass, every output is again the same as before apart from the stamps: the stages at seed 7 are equal, file by file, in Python and in Rattle, and each language before and after, with the stamp's `bench` and `id` masked, and with the three hashes that hold the stamp masked too (`predictions.sha256`, a summary's `predictions_sha256`, and a log line's "predictions.json, sha256 ..."). These changed besides:

- **The device file gained one figure**, `house.drive_start`. So its sha256 changed, and so does whatever names the device file by its hash: the viewer's stamp, and the `inputs` of an engine's stamp. A device file composed for the twin carries the figure. The twin's own outputs are the same, byte for byte, on the three stations that run the drive (`trip-deep-drive-short`, `house-quick`, `trip-quick`).
- **`circuit_stations/golden/limits.json` gained three limits** (`high_voltage` 1.1, `low_voltage` 0.88, `wait` 300), which the control board's rules now ask for. They are what `bench/spec.py`'s `L` gives under the default profile, as the fixture's other limits are.
- **`results/` is left as it is**, so bench/test.py's `the_scorecard_is_of_this_run` fails on `stamp.bench` and `stamp.id` alone, as after the first pass.

### Tactical calls

- **A fact's home is the file that its owner already reads.** The score's facts went to `engine/engine.json`'s `score`, which the engine already read, not to `bench/classspec.json`: which way a figure is better is the score's, and the class specification's index borrows it. The low line went to `bench/circuit.json`, where the stage already read it. The stamp's facts went to `engine/engine.json`'s `stamp`.
- **`engine/engine.json` named the weights twice**, as `score.weights` and `stamp.weights`. The stamp now names the score's.
- **`bench/classspec.json`'s mains draw says `over_low_line: true`** in place of `"over": 0.9`. The draw is divided by the low line; it does not hold a number of its own.
- **The engine no longer falls back to its own counts** (400, 300 and 4000 characters) when `engine/engine.json` lacks them. It refuses, as it does for every other fact it lacks.
- **`gates/`'s functions take the facts as arguments** (`Held`, `Leave`, the low line, the digits). The crate reads nothing; its command line reads `engine/engine.json`, `bench/classspec.json` and `bench/circuit.json`, with a flag for each.
- **A path that a reader opens to read its own facts is a reference, not a copy.** `circuit_stations/` opening `bench/kinds.json` is like an import, as `bench/deck.py`'s opening it was. Where the choice of file is itself a fact (which weights score a design), it has one home.
- **Test fixtures keep their own copies.** `classspec/tests/given/classspec.json` still holds `better` and `builds.low_line`, and the test gives them as the command lines give `engine/engine.json`'s and `bench/circuit.json`'s. `circuit_stations/golden/given/circuit.json` gained the `run` block. A fixture is a frozen input, not a second home.
- **The guard is a Python test, not a `#[test]`.** A Rattle test sees only the files of its own Bazel package, and the copies it looks for are in every package. The guard runs first in bench/test.py, so the older failing check there does not hide it.

### Tactical calls of the second pass

- **`volts * 0.9` in `twin/src/rig.rs` is not the low line.** It is the voltage that a drive's capacitor holds when a case begins: 90 % of the case's own mains peak, near where a rectifier's capacitor runs, so that the 30 cycles before the 10 that are averaged settle it. The low line is a share of the *rated* voltage that the hand formulas take as the line. So it got a home of its own, `house.drive_start`, beside the drive's other figures in the device file's `house` section (test conditions, until `conditions/` exists). It is marked ? with the source `design`. The twin reads it as a share: 900000 ppm over 10^6 is the double 0.9, so every run is the same.
- **The limits file's path stays in the port's code, not in a data file.** Where an adapter keeps its files is that adapter's own method, as the pin's path (`PIN`) is. Writing it into `requirements/specification.json` would change the pin's hash, which every engine stamp names.
- **`place/`'s library takes the path from its binary.** The library is proved safe and reads no specification; `//spec/pinned` starts `git` and is not proved. So the binary asks `spec_pinned::limits_path` and hands the path to `Context::new`, and the library's `stamp` hashes it. The binary hands over the class's pin and class file in the same way (`Setup`).
- **The headline names its limit, not its figure.** `tests/run.json` says `"limit": "island"` and `"headline": "{limit} s trip"`; the figure is the limit under the default profile, in its SI unit, written as Python's `format(x, 'g')` (`pyjson::general(x, 6)` in Rattle). `tests/carry.py` now reads the verdict's block of `tests/run.json` (headline, limit, which station's first line, which line of which station): a swap of constants in its last print. It still does not read the plan of steps.
- **The control board's three limits are read under the run's profile.** No profile of the four changes `high_voltage`, `low_voltage` or `wait`, so every result is the same; a profile that changes one now changes the rules, as it should. In Rattle, `gates::small::small` takes a `Limits` port, as `complete` does, and reads the three once, into `Mains`; `circuit_stations/` hands it its own limits through a small adapter (`Gated`).
- **The words of `score.py`'s other twin stations** (relay, jump, sun, wave) are cut at the trip adapter's `keep_said`, as the same function already took the trip adapter's `said_nothing`.
- **A fact may have two homes in the guard: a Python program and its own Rattle port**, while both run (the limits file's path). The guard's pattern for the twin's program matches code (`ROOT`, `root` or `parent` beside the path), so the data file `tests/control-faults.json` is listed below rather than flagged.
- **`viewer/test.py` takes the limits file from the viewer's own facts** (`viewer/viewer.json` `limits`), as its port `viewer_build/cli/viewer_check.rs` does; it built the path by hand.

### Left as they are, and why

- **Copies between a Python program and its own Rattle port** that are one program's method in two languages: the stages' counts of draws, salts and thresholds (`stages/sNN_*.py` and `lifecycle/`, `place/`, until the stages' Python was retired on 21 December 2026; stage 4's in `stages/s04_test.py` until the grading group goes), the control board's rules (`bench/small.py`, `gates/src/small.rs`), the hand formulas' constants (`bench/complete.py`, `gates/src/complete.rs`), the normal and gamma approximations (`stages/common.py`, `stages/draw.py`, `draw/`, `lifecycle/`), the labels "runs that ended" and "run" (`bench/stations.py` and `circuit_stations/`; `bench/score.py` and the engine), and the device that the stages run by default (`stages/common.py`, `place/`; `bench/faults/faults.json` names it too). The byte-for-byte runs catch any drift between them, and the Python goes when its port is equal. Each belongs in a data file when its stage or crate gets one. The grading group's Python went on 21 December 2026, and the full run's, `bench/small.py` and `bench/stations.py` among it, the same day: of these copies, only the Rattle's are left.
- **The engine stamp's required fields** (`engine/src/stamp.rs`'s `REQUIRED`, 11) are a different fact from the fields every score's stamp must have (6): they are what the proved seal checks.
- **The `gates` command line's default file names** (`bench/kinds.json`, `bench/functions.json`, `bench/board.json`, `bench/weights.json`): each can be changed with a flag, and the engine names its own in `engine/engine.json`.
- **Copies in folders that other work holds tonight**, not touched: `control/README.md` names a scratch folder outside the repository; `tests/control-faults.json`, the plan of the faults that `tests/control.py` plants in `control/`, names the twin's program, `bazel-bin/twin/twin`, which is `engine/engine.json`'s `adapters.twin.program`.

The second pass searched the Python and Rattle code of `bench/`, `stages/`, `place/`, `engine/`, `gates/`, `classspec/`, `circuit_stations/`, `fullrun/`, `keep/` and `compare/` for figures and names of this device or one test. What it moved is in the table above. What it left, with the home each belongs in:

- **Words that give a figure the stage already reads as an input.** The figures that the stages compute come from the device file, `worlds/`, `places/` and the limits file; these words copy them. Stage 2 to 10 and `lifecycle/`: "250 W" (the device's `rating.power`); stage 6: "3 A", "15 A" (`rating.current`, the receptacle's rating in `places/house.json`); stage 5: "8 screws" (`case.screws`); stages 3 and 4: the Y capacitors' 4.7 and 2.2 nF (the parts' values), the hipot's 1500 V and the golden unit's 1240 (`worlds/assembly.json`); stage 4's prompt: "120 %" and "61 Hz"; `bench/stations_table.py` and `classspec/`: "25 %"; stage 7: "the 160 ms of BC Hydro DGTIR", and stage 8: "every unit stops within 0.16 s" (the limits file's `island`). A device with another rating gets the right figures and stale words. Each belongs read from its home and written as stage 8's rules now are. Left for the pass that gives each stage a file of its own (Not done yet, 3), because each needs its format in two languages. The two words of `island` wait also for a reader: `place/`'s library has `rule_figure`, which gives a rule's first word (160), but no SI reader, and it is proved and reads no Specification.
- **Figures that belong in `places/` or `worlds/` and are not there yet**: the house's 120 V leg in stage 6's arithmetic (`trip_high * 120`, a kettle's amps), the rooftop's 240 V; stage 9's 59.0 Hz and the dips' recovery thresholds; stage 4's thresholds; the draw counts of stages 6 to 10. Their home is the place's or the world's file. Adding a figure there changes that file, and the stages print `places/*.json@HASH` in each summary, so the move changes outputs beyond the stamps. Left for a pass that may change outputs.
- **Lists that copy a file.** Stage 9 names its seven profiles and "BC Hydro, fixed" in code: a copy of `places/province.json` `profiles`, `utility` and the input `device_profile`; stage 7 names some too. `bench/score.py`'s list of the twin's other stations (relay, jump, sun, wave) copies `engine/engine.json`'s adapters. Their home is the file each copies; left because each is the order of a loop whose outputs are written in that order, and the file's order must be shown to be the same first.
- **Part types, designators and nets named in code.** The gates (`gates/`) read theirs from data since the third pass ("Names of this device in the gates", below). Still in code: `chip-fuse` and `mains-terminal` in `bench/complete.py`, `bench/family.py` and `bench/small.py`, and the nets and pins in `bench/small.py`'s and `bench/complete.py`'s rules, the Python twins of `gates/`, which go when their port is equal; the nets PV, PGND, LINK, HRET, BRET, L and N and each kind's pin pairs in `bench/family.py`, the Python twin of `family/`, which reads them from `roles`; the designators K1, C1 to C4, T1, T2, L3, L4, J1 to J3, F1 and U6 in stages 3 and 5 and `lifecycle/`. Their home is `bench/family.json` (roles), `bench/kinds.json` (a type's kind) and the device file. `bench/complete.py`, `bench/family.py` and `bench/small.py` were retired on 21 December 2026.
- **The device and folders that the programs use by default**: `devices/micro-inverter.json`, `results/micro-inverter`, `results/bench`, `results/stages`, `specification/common.json` and the catalogue's path. Each can be changed with a flag; their home is `engine/engine.json`, as the twin's program now is. Left because `results/` is not touched in this pass.
- **Settings of a method, not facts of a device**: the Onderdonk constants of a fuse's melt, the deck's node names, workers and timeouts, the KEPT keys, the SPREAD marks, seed 7, and the top folders `home` and `tmp` that mark a path of this machine in `bench/keep.py` and `keep/core` (a copy of `tests/run.json` `keep.paths.machine`, which `keep/core` reads in the full run). They stay in code with the method.

## Pins of the chip in the twin (22 December 2026)

The twin's chip and firmware stations and the crate `chip` named this board's pins and the parts behind them in code. They read
them from data now:

| Name in the code before | Now read from |
| --- | --- |
| PA10, PA11, PA12, PA15, PB3, PB5, PB7 and PB0: the stop, the bridge, the relays and the lamp (`chip/src/parts.rs`) | the composed device's `program.drives`, and the chip's pins in the design; `chip::Facts` carries them as `Board` |
| DIS, IN1, AH, RL1, LED, VL and the others (`twin/src/firmware.rs`) | `program.drives` and `program.reads`, which the composer puts together: the orders and the readings of the lines and the link from `bench/board.json`, the current's and the heat's from `bench/family.json` `sense`, and the stop, the lamp and the panel's reading from the class file |
| U6, the chip | `program.chip` of the class file |
| R26 to R45 and C25 to C37, what stands behind each pin that reads (`twin/src/soc.rs`) | the resistors and capacitors at the net, in the design (`twin/src/program.rs`) |
| R41, beside the thermistor | the one resistor at the net `program.reads.heat` |

Three things stay in code, and another board is refused by name for each: the two switches have to be at PA8 and PA9, where the
program's timers are; the current has to be at PA1, where the amplifier is; and the readings have to be at PA0 to PA7. The
thermistor's 4,160 ohm at 50 degrees is still a constant (`WARM`).

## Names of this device in the gates

On 21 December 2026 (the third pass) the gates (`gates/`) stopped naming this device's nets, pins and part types in their code. David asked for a platform of configuration files and specifications, with no value in code that belongs to one device or one test. The gates now take each name from the file where the Python Bench or another reader already reads it, or from `bench/family.json` where no file held it. Code holds the method; files hold the facts.

`gates/src/roles.rs` reads them once, into `Roles`, and `Circuit::new(device, kinds, roles)` keeps the roles and the kinds beside the parts. Every caller hands them in: the gates' command line (its new `--family`, beside `--circuit` and `--board`), the engine (`gates_of` and the trip station, from the files that `adapters.circuit` names), `circuit_stations/` (its `Design`), `classspec/` (`builds::share` and its command line) and `family/bench/`. `told_to_the_twin` takes the roles too.

| Name in the gates' code before | Now read from | Read there before by |
| --- | --- | --- |
| The nets PV, PGND, L and N that the power starts from (`circuit.rs` `Nets::of`), and PV, PGND (`panel_side`) | `bench/family.json` `roles.panel`, `panel_return`, `line`, `neutral` | `bench/deck.py`, `family/`, `circuit_stations/` |
| L, N, LINK, HRET, BRET in `complete.rs`, `small.rs` and `trace.rs` | `roles.line`, `neutral`, `link`, `link_return`, `bridge_return` | the same |
| The chip's ground GNDM and supply M33 | `bench/family.json` `sense.ground`, `sense.supply` | `bench/deck.py`, `bench/family.py`, `family/` |
| The drivers' ground GNDP | `bench/family.json` `board.drive_ground` (new) | — |
| The chip's pins that read the line, the neutral and the link, PA0, PA4, PA6 | `bench/circuit.json` `nets.reads` | `bench/stations.py`, `bench/deck.py`, `circuit_stations/` |
| The chip's pin that reads the panel, PA5 | `bench/family.json` `sense.reads` (the read named `panel`) | `bench/family.py`, `family/` |
| The chip's pins PA10 (holds the drivers off), NRST and BOOT0 | `bench/family.json` `board.chip.stop`, `reset`, `start` (new) | — |
| The nets the chip reads the current and the heat on, VI and TH | `bench/family.json` `sense.current`, `sense.heat` (new) | — |
| The orders of the two phases, IN1 and IN2 | `bench/board.json` `orders`, the rows whose role is `phase`, in the file's order | `bench/small.py`, `gates/` (rule 17) |
| A relay's contacts C1 and C2 | `bench/kinds.json` `power_pins.ends.relay` | `bench/deck.py`, `gates/` (`Kinds`) |
| A choke's windings A1–A2 and B1–B2 | `power_pins.joins.choke` | the same |
| A switch's drain D and source S | `power_pins.ends` of its kind | the same |
| A transformer's switched end SW | `power_pins.joins.transformer`, the second pin of the first pair | the same |
| The mains terminal's blades L and N | `power_pins.joins.mains` | the same |
| A switch's gate G | `bench/family.json` `roles.gate_pin` | `family/` |
| A hand-in relay's drive pin COIL | `bench/family.json` `pins.relay`, the pin that `roles.drive_pins` names | `bench/family.py`, `family/` |
| The reference relay's coil A1 and A2 | `bench/family.json` `reference_types.relay_coil` (new) | — |
| The reference transformer's winding AS that fills a store | `reference_types.store_winding` (new) | — |
| The chip fuse, `chip-fuse`, as no fuse of the mains | `bench/kinds.json` `power_pins.carry.fuse.except` | `bench/deck.py`, `gates/` (`Kinds`, for the power) |
| The mains terminal, found by its type `mains-terminal` | found by its kind, `mains`, which `bench/kinds.json` gives the type | `bench/deck.py`'s `blades` |
| The shunt's type, `shunt` | `bench/family.json` `builder.derive.shunt_type` | `family/` (`derive.rs`) |
| What the reference's `film-x2`, `film-x2-small` and `bulk` stand for | `reference_types.stand_for` (new) | — |
| The crystal's type, `crystal` | `reference_types.crystal` (new) | — |
| The kinds on the way to the mains, `coil`, `choke`, `fuse`, `relay` (`complete.rs`'s `WAY`, `small.rs`'s `spread`) | `bench/family.json` `roles.path` | `bench/deck.py`, `family/`, `circuit_stations/` |

bench/test.py's `each_fact_is_written_once` now checks these too, as nine facts: each home's pattern is its JSON, and the others match the Rattle code's ways of writing a name (`net("…")`, `Nets::of(&["…"`, `pin("…")`, `type_name == "…"`), so a name written back into a grader's Rust fails the test. A planted copy of each, in `gates/src/small.rs`, failed all nine.

### The renamed copy

As a test that the names come from data, a copy was made of 148 device files (the reference, 12 built hand-ins and the 135 devices of the three fault sets), of `bench/family.json`, `bench/circuit.json` and `bench/board.json`, with every net and every designator given the prefix `Q_`; no copy held an old name. The gates' command line ran `complete` and `small` on each copy, with `--family`, `--circuit` and `--board` pointing at the copies. With the prefix taken off, 287 of the 296 answers were the same as on the originals, byte for byte. The other 9 had the same findings, and differed only in `small`'s summary, which cuts its first broken place at five characters (`small.py`'s `[5:]`, `small.rs`'s `after_five`): five is `part:`, and for a net (`net:`) it eats the net's first letter too, so `net:VK` gives `K` and `net:Q_VK` gives `_VK`. That cut is the method's, the same in both languages; it is left, since a fix changes the summaries. The script is not kept in the repository.

### What changed in the outputs

Every output is the same as before apart from the stamps' hash of the graders, and so each stamp's `id`: `bench/family.json` and the gates' files are graders, and `gates/src/roles.rs` is a new one (192 files of graders become 193). So bench/test.py's `the_scorecard_is_of_this_run` fails on `results/micro-inverter/scorecard.json`'s `stamp.bench` and `stamp.id` alone, as after the first pass; `results/` is left as it is. `bench/family.json` gained `board.drive_ground`, `board.chip`, `sense.current`, `sense.heat` and `reference_types`; no reader of the file before looks at them. The fixtures `family/bench/given/family.json` and `circuit_stations/golden/given/family.json` are copies of it again.

### The proofs

No proved function took a name. `gates/src/gate.rt` (`decide`) and `gates/specs/Score.antt` take scores and weights, and `family/`'s `holds.rt` and `apart.rt` already read their names from data. Every proof is unchanged and still checked.

### Tactical calls of the third pass

- **The read pins stay where the decks read them.** `bench/circuit.json` `nets.reads` names the chip's pins that read the line, the neutral and the link, and its `about` says so; the gates read them there. The panel's pin is only in `bench/family.json` `sense.reads`, so the gates read it there. `bench/family.json`'s `sense.reads` holds the line's and the link's pins again, a copy that was there before this pass. Its home is one of the two; left because `bench/circuit.json` is outside this pass, and `bench/family.py` reads the divider's top nets beside each pin.
- **New names went to `bench/family.json`**, the family's file, which the Python reads, beside the names of its kind: the drivers' ground and the chip's three pins under `board` (the control board that every hand-in keeps), the current's and the heat's nets under `sense` (what the chip reads), and what the reference's own types are under a new `reference_types`. `bench/kinds.json` would be the home of a type's kind (crystal, chip-fuse have none there), but it is outside this pass.
- **Pins of a kind come from `bench/kinds.json` by name, and the part's own pin is still asked strictly.** A relay's contacts are `ends.relay`; the gates ask `pin_strict("C1")` with the name from there, so a part that lacks the pin gives the same error as before.
- **The mains terminal is found by its kind**, `mains`, as `bench/deck.py`'s `blades` finds it. Only the terminal has that kind.
- **The chip's fuse is left out by `carry`'s `except`**, which says the same thing: its type carries no main current. A coil or a relay has no `except`, so it is never left out, as before.
- **The role words stay in the code**: `line`, `neutral`, `link` and `panel` for the reads, `phase`, `high`, `low` and `relay` for the orders. They are the method's names for what a rule checks, and the files name which net or pin plays each.
- **`Roles` is read from two files**, `bench/family.json` and `bench/circuit.json`, and every caller hands both; the engine reads both from `adapters.circuit`, already read before the gates run, so the stamp's ledger keeps its order.

### Left in the gates' code, and why

- **Kind words**: `res`, `cap`, `cap-y`, `relay`, `fet-low`, `fet-high`, `fet-small`, `choke`, `transformer`, `fuse`, `mains` and the like. A rule is about a kind, and which kind it checks is the method; each type's kind is data (`bench/kinds.json`), so a device with other types needs no change. `family/README.md` (Not done yet 7) says the same of `family/`.
- **Role words**: the net kinds `riding` and `divided`, the reads' `line`, `neutral`, `link` and `panel`, the orders' `phase`, `high`, `low` and `relay`, and which reads sit at the middle. The files say which net or pin plays each role; the rule is what it checks of that role.
- **A kind's word in a type's name**: `contains("fuse")` in `small.rs` and `contains("thermistor")` in `trace.rs`, as `bench/small.py` does, and a catalogue part's plain word `shunt`. `bench/kinds.json` gives the chip fuse no kind and has no kind for a thermistor. Their home is a kind there; left because `bench/kinds.json` is outside this pass, and a new kind changes what `bench/deck.py` and `family/` take each type for.
- **The pins of the control board's drivers and supplies**: `GND`, `VSS`, `VSSA`, `VSSB`, `VDD`, `VDDA`, `VDDB`, `VCCI`, `DT`, `DIS`, `FB`, `EN`, `IN`, `OUT`, `INA`, `INB`, `OUTA`, `OUTB`, `+IN`, `-IN`, `-OUT`. They are the sheet's names of the pins of the given board's chip types, a fact of each part type and not of this device: a second device with the same chips has the same names. Their home is each type's pin list with a function role (Not done yet, 2), which a rule would ask for by function; left for that pass, with the same names in `bench/small.py`.
- **The thresholds of each rule**, as `gates/README.md` says ("Not yet so").
- **The Python twins**, `bench/complete.py` and `bench/small.py`, kept their copies of every name above, in single quotes, until they went on 21 December 2026; the guard's patterns match the Rattle code only, so they don't fail on them.
- **The trip adapter's words in `engine/engine.json`** (`terminal_type` `mains-terminal`, `terminal_pins` `L` and `N`, `main_fuse_type` `chip-fuse`, `relay_pins` `C1` and `C2`), which the engine's trip station reads to rewrite a hand-in for the twin: a copy, in data, of `bench/kinds.json`'s facts. Left because `engine/engine.json` is outside this pass.
- **The engine calls the gates**, so `engine/src/stations.rs` changed where it does (`gates_of`, the trip station, `roles_of`): `Circuit::new` and `told_to_the_twin` take the roles. Nothing else in the engine changed.

## Choosing the class

Added on 21 December 2026, on the branch `class-profiles-audit`. Before it, the class came from one file, and a design of any other class was graded against the micro-inverter's limits with no refusal.

- **A design names its class** under `class`. A design that names none is of the class that `requirements/specification.json` pins, as before. `devices/micro-inverter.json` names its class since the class files came, later the same day.
- **Each class has its own pin.** `requirements/specification.json` is the default. Another class's pin is `requirements/specifications/CLASS.json`, with its limits in `requirements/limits/CLASS.json` and its test rows in `requirements/CLASS.json`.
- **A mismatch is refused**: a design and a specification of two classes, a limits file and a pin of two classes, `bench/classspec.json` (which now says whose merits it explains) with another class's merits, and a class file that names another class.
- **Each class has one file, `classes/CLASS.json`**, since later that day. It names the class's stations, fact files, worlds, places, pools and results folders (classes/README.md, with the tactical calls and why). `engine/engine.json` keeps only what is the same for every class.
- **Who asks.** Every caller of `spec_pinned::load` gives it the class of the design it works on (`load_for`), and every program finds the class's files through `//classes`: the engine, the ten stages, the class specification and the scorecard, the circuit stations, the family builder, the papers, the faults, `ask`, `compare`, the full run and the firmware tools. `bench/spec.py` was retired the same day.
- **A program with no design takes the pinned class**, and that class's own device: `stages`, `ask`, `faults`, the stations table and the live checks.

`bazel run //second_class` (after building the programs its first lines name, in second_class/main.rs) loads PLUGS's smart-plug draft, with stand-in limits and a six-part test board, and says which steps work. What still stops a second class is in PLUGS's `research/2026-12-21-hard-coding-audit.md`.

## Not done yet

1. The `model/` crate, after both sessions agree on the shapes above.
2. Splitting the device file as sorted above, and one file per part type.
3. Stations and instruments as files: stage 4's `STATIONS` and `RIGS`, and the twin's stations, which today hold their limits through the device file and their conditions in code.
4. Stable finding ids.
5. The check for literals in graders.
6. Asking the whole-stack session to read this file. This session can't message it, so the note goes through Ops, on the task "Architecture and data model".
