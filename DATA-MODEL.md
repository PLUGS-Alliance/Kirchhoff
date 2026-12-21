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
| **Front doors** | (these drive the core) | the command line; `bench/mcp.py` | the Rattle MCP server in `server/` |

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
| **Place** | the inputs of stages 6 to 10: a house, a feeder, a city, a province, a country, each input with a range, a mark and a source | in the stage's Python | `places/<id>.json` |
| **World** | the facts of stages 1 to 5, the made world a stage runs in: the sellers and their terms (supply), the line's defects, seconds and what each look sees (assembly), the rigs, stations and a sound unit's figures (test), the seconds of each action and the streams (teardown), and the scripted plans each stage grades beside a model's; each figure with its unit, mark and source | `worlds/<id>.json`, read by `stages/sNN_*.py` and the Rattle crate `lifecycle/` | the same; sections move out as their entities get files of their own (`stations/`, `instruments/`, `factories/`) |
| **Pool** | the designs or units a stage judges, drawn from a seed | `stages/pool`, `results/stages/*/pool.jsonl` | the same, hashed in the stamp |
| **Weights** | how much each figure of merit counts in the index | `bench/weights.json` | the same, set by PLUGS |
| **Finding** | one station's result: a stable id such as `H11.blade_v`, the figure, the limit key, the verdict | twin output files; ids are the start of a sentence today | the same, with stable ids |
| **Score** | the gates, completeness, the index, the figures, and the stamp | `results/bench/`, `results/stages/` | the same |
| **Stamp** | the specification's pin, the limits file, the requirement rows, the graders (and which of them are proved), the pool, the weights, the profile | `stages/common.py` | the same, made by the Rattle engine |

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
- **Every figure has a mark and a source.** `materials/test.py` checks this for the materials today. The `model/` crate will check it for every file.
- **Every score has a full stamp.** `review/check.py` does this today.
- **Each fact is written once.** bench/test.py's `each_fact_is_written_once` checks the facts in "Facts written once".

## Facts written once

Each fact below was written in two or more places until 21 December 2026. Now it is written in its home, and every reader reads it there; the Rattle crates read the file at run time, as they read the rest. bench/test.py's `each_fact_is_written_once` fails if one of them gets a copy outside its home again (results, prose and test fixtures may quote them).

| Fact | Home | Readers |
| --- | --- | --- |
| The files the stamp hashes as the graders | `engine/engine.json` `stamp.graders` | the engine, `stages/common.py`, `place/`, `classspec/` |
| Which way each figure is better | `engine/engine.json` `score.better` | the engine, `bench/score.py`, `bench/classspec.py`, `bench/scorecard.py`, `gates/` (by its command line), `classspec/` |
| The clamp of a ratio, the floor of the least margin, what the least margin leaves out, the digits of a score | `engine/engine.json` `score` | the engine, `bench/score.py`, `gates/` (by its command line) |
| The bounds and digits of a ratio against the best so far | `bench/classspec.json` `against_best` | `bench/classspec.py`, `classspec/`, `gates/`'s `best` |
| The bill's plain parts and winding, the board's mark, the parts counted more than once | `engine/engine.json` `bill` | the engine, `bench/score.py` |
| The trip station's file names, words, counts of characters and "it said nothing" | `engine/engine.json` `adapters.trip` | the engine, `bench/score.py` |
| How the twin is run and read | `engine/engine.json` `adapters.twin`, `stations.device.run`, `design.device_has` | the engine, `bench/grade.py` |
| What the Python judge answers with | `engine/engine.json` `adapters.python` | the engine, `bench/score.py`'s `judged` |
| The low line, as a share of the rated voltage | `bench/circuit.json` `stations.stage.low_mains` | `bench/score.py`, `bench/complete.py`, `bench/classspec.py`, `circuit_stations/`, `gates/` (by the engine and its command line), `classspec/` |
| The circuit stations, their order, and those for a whole device file | `bench/circuit.json` `run` | `bench/stations.py`, `circuit_stations/` (its judge, command line and golden test), the engine's circuit adapter |
| The stamp's pool folders and files, test rows, stand-in for the weights, digits, and the fields every score's stamp must have | `engine/engine.json` `stamp` | the engine, `stages/common.py`, `stages/place.py`, `place/`, `loopcheck/` |
| Which file holds the weights, and which table in it | `engine/engine.json` `score.weights`, `score.weights_key` | the engine and its stamp, `bench/score.py`, `bench/classspec.py`, `stages/common.py`, `place/`, `classspec/` |

### What changed in the outputs

Every output is the same as before, byte for byte, apart from these:

- **The viewer's stamp.** `viewer/build.py` and `viewer_build/` kept each file's sum under its name alone. The device file, its limits and its hints are all `micro-inverter.json`, so the last one read won and the device file's own sum was lost. Both now key each file by its path from the repository's root, and a file outside the repository by its name alone, so that no folder of the machine is on the page. The stamp leaves out the viewer's own files by their exact names, so the hints in `viewer/sheets/` are listed. The reference page's stamp went from `57c214e18c41` with 11 files to `4ec2a7b23ffc` with 13. Both builders still make the same page.
- **The stamps' hash of the graders, and so each stamp's `id`.** The graders' files changed, so their hash changed. Python and Rattle still give the same stamp. The results kept in `results/` were made before, so they carry the old hash until they are made again: bench/test.py's `the_scorecard_is_of_this_run` fails on that alone (`results/micro-inverter/scorecard.json`'s `stamp.bench` and `stamp.id`), and this work leaves `results/` as it is.

No two copies disagreed: every copy held the same value as its home.

### Tactical calls

- **A fact's home is the file that its owner already reads.** The score's facts went to `engine/engine.json`'s `score`, which the engine already read, not to `bench/classspec.json`: which way a figure is better is the score's, and the class specification's index borrows it. The low line went to `bench/circuit.json`, where the stage already read it. The stamp's facts went to `engine/engine.json`'s `stamp`.
- **`engine/engine.json` named the weights twice**, as `score.weights` and `stamp.weights`. The stamp now names the score's.
- **`bench/classspec.json`'s mains draw says `over_low_line: true`** in place of `"over": 0.9`. The draw is divided by the low line; it does not hold a number of its own.
- **The engine no longer falls back to its own counts** (400, 300 and 4000 characters) when `engine/engine.json` lacks them. It refuses, as it does for every other fact it lacks.
- **`gates/`'s functions take the facts as arguments** (`Held`, `Leave`, the low line, the digits). The crate reads nothing; its command line reads `engine/engine.json`, `bench/classspec.json` and `bench/circuit.json`, with a flag for each.
- **A path that a reader opens to read its own facts is a reference, not a copy.** `bench/deck.py` opening `kinds.json` is like an import. Where the choice of file is itself a fact (which weights score a design), it has one home.
- **Test fixtures keep their own copies.** `classspec/tests/given/classspec.json` still holds `better` and `builds.low_line`, and the test gives them as the command lines give `engine/engine.json`'s and `bench/circuit.json`'s. `circuit_stations/golden/given/circuit.json` gained the `run` block. A fixture is a frozen input, not a second home.
- **The guard is a Python test, not a `#[test]`.** A Rattle test sees only the files of its own Bazel package, and the copies it looks for are in every package. The guard runs first in bench/test.py, so the older failing check there does not hide it.

### Left as they are, and why

- **Copies between a Python program and its own Rattle port** that are one program's method in two languages: the stages' counts of draws, salts and thresholds (`stages/sNN_*.py` and `lifecycle/`, `place/`), the control board's rules (`bench/small.py`, `gates/src/small.rs`), the hand formulas' constants (`bench/complete.py`, `gates/src/complete.rs`), the normal and gamma approximations (`stages/common.py`, `stages/draw.py`, `draw/`, `lifecycle/`), the labels "runs that ended" and "run" (`bench/stations.py` and `circuit_stations/`; `bench/score.py` and the engine), and the device that the stages run by default (`stages/common.py`, `place/`; `bench/faults/faults.json` names it too). The byte-for-byte runs catch any drift between them, and the Python goes when its port is equal. Each belongs in a data file when its stage or crate gets one.
- **The path of the limits file**, `requirements/limits/{class}.json`: the specification adapters (`bench/spec.py`, `spec/pinned/`) find it, and the stamps of the stages (`stages/common.py`, `place/`) and the engine's disk adapter write it again. The stamps should ask the specification port for it; that is a change to the port, for later.
- **The engine stamp's required fields** (`engine/src/stamp.rs`'s `REQUIRED`, 11) are a different fact from the fields every score's stamp must have (6): they are what the proved seal checks.
- **The `gates` command line's default file names** (`bench/kinds.json`, `bench/functions.json`, `bench/board.json`, `bench/weights.json`): each can be changed with a flag, and the engine names its own in `engine/engine.json`.
- **Copies in folders that other work holds tonight**, not touched: `twin/src/rig.rs` drives the rig at `volts * 0.9` (it may be the low line; the twin keeps its own); `control/README.md` names a scratch folder outside the repository; `tests/`, `materials/`, `bench/faults/`, `firmware/` and `bench/compare.py` are being ported.

## Not done yet

1. The `model/` crate, after both sessions agree on the shapes above.
2. Splitting the device file as sorted above, and one file per part type.
3. Stations and instruments as files: stage 4's `STATIONS` and `RIGS`, and the twin's stations, which today hold their limits through the device file and their conditions in code.
4. Stable finding ids.
5. The check for literals in graders.
6. Asking the whole-stack session to read this file. This session can't message it, so the note goes through Ops, on the task "Architecture and data model".
