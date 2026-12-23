# Kirchhoff

Kirchhoff is a circuit board designer with no editor. An agent draws the schematic and the copper through an MCP server, and a person looks at the picture. The server takes an edit only if the checks accept it, and it writes KiCad files only for a board that passes every check. The checks are in [Rattle](https://github.com/anthropics/rattle), a research-preview language that proves code against a written specification.

It is made in the open by [PLUGS Alliance Canada](https://plugsalliance.ca), a not-for-profit that works on home energy devices that are safe for the home, the street and the grid. Whoever sets the test shouldn't be selling to the AI labs or to the device makers, so PLUGS sells neither AI models nor devices.

**Don't order a board from this.** It is a research tool and a first slice. The distances are targets for a test (`rules.json`), not a standard's figures. No qualified person has reviewed the rules or the example.

The same checks now carry a whole device: one file says everything about a micro-inverter, and a row of stations reads it, from the schematic and the firmware to the heat in its box. Read [`twin/README.md`](twin/README.md).

## Where it stands, 21 December 2026

Everything below is the twin's own calculation. Nothing has been measured on a real board yet ([`GAPS.md`](GAPS.md), gap 1).

| Piece | What it does now | Read |
|---|---|---|
| The device | A micro-inverter of 131 parts and 80 nets, with a source for each figure, read by 50 test stations | [`devices/`](devices/), [`STATIONS.md`](STATIONS.md) |
| The stages | Ten stages on one path: design, supply, assembly, test, teardown, house, neighbourhood, city, province, country | [`stages/`](stages/), [`results/stages/`](results/stages/) |
| The Bench | A model gets a brief and a catalogue of 70 real parts and designs the inverter's power circuit. The stations grade it; a failed gate scores 0 | [`bench/README.md`](bench/README.md) |
| The product | The enclosure, lid and gasket as STEP files and an A3 drawing, a bill of materials, and a 3D board. Fit holds 104 of 105 findings, insulation 179 of 179, and the parts on their lands 238 of 253: the board is not fit to order | [`PRODUCT.md`](PRODUCT.md) |
| One run, one page | One run's result in one offline page, from the score down to each part, net, test, trace and gram, stamped with a hash of each input | [`runview/`](runview/), [`runs/2026-12-21-reference/`](runs/2026-12-21-reference/) |

**What the first Bench run showed (20 December).** Four models answered, each with two retries. No first answer passed. The models were near complete on every answer (95 to 100 % of the brief) but broke hard physical limits: a relay closing at the mains peak, a surge past the parts' rating, noise over the limit, voltage left on the plug's blades. After two retries, two of four passed every gate. Each model had one run, and the harness was mended while they answered, so read the order with care.

**The reference passes since the evening of 21 December.** In the reference run earlier that day, PLUGS's own design failed one gate, the trip test under Hydro-Québec's settings, and scored 0.4993 of 1. It stayed on for too long in 2 of 214 runs on bad mains, and cut off in 4 of 516 runs on healthy mains. Its longest island was within the limit, at 1.58 s of 2 s. Its page is kept as that run found it. The control code was then mended (gap 28 in [`GAPS.md`](GAPS.md)), and the last full run passes 41 of 41 station runs, so the same sum gives 0.9993. The test of that gate changed the same day too, but the change is not why it passes: the mended program passes the old form as well, with the same 2 of 516 healthy runs cut off, 0.39 % of the 0.5 % allowed. Those two take an instant step of the frequency, which is still open. So is one more test, outside the 41: a jump of the mains on the chip's model under Hydro-Québec, where 2 of 216 healthy steps are cut off, 0.93 %. All of it is a simulation: nothing has been built or measured.

## What is here

| Folder | What it holds | Proved? |
|---|---|---|
| `board/` | Distances, copper against schematic, copper against fuse | Proved in Rattle: the code keeps `board/specs/` |
| `circuit/` | Wiring, insulation and voltage limits of the schematic | Proved in Rattle: the code keeps `circuit/specs/` |
| `units/` | The shared list of units, and products rounded to a known side | Proved in Rattle |
| `control/` | The inverter's control code. Its trip guard never misses and never cries wolf | Proved in Rattle: the guard keeps `control/specs/`. The rest is proved not to panic or overflow |
| `firmware/` | The program for the inverter's chip: the proved control code, with drivers, a small kernel and a watchdog round it. Don't run it on mains | Tested on `chip/` |
| `chip/` | A model of that chip, an STM32G431, which runs the program's bytes | Tested |
| `renode/` | The same program on Renode, a chip emulator that we didn't write | A check that the program starts |
| `cortex/`, `chips/` | A Cortex-M4 with its interrupt controller and watchdogs, built from a chip's file. The device doesn't run on it yet | Tested against Renode by `cortexcheck/` on three chips |
| `server/` | The MCP server | Tested |
| `drawing/` | The tools, the translation to what the proved crates check, the KiCad and SVG output | Tested |
| `device/`, `json/` | The reader of a device file | Tested |
| `layout/` | The search for places and for ways of the copper. The proved crate judges what it finds | Tested |
| `twin/` | The stations | Tested |
| [`SPEED.md`](SPEED.md) | How long each station takes, what made the trip faster, and how to keep answers and choose what to run | Measured |
| `classes/` | One file for each class of device: its stations, facts, worlds, pools and results. Every program finds them there | Checked |
| `home/`, `homecheck/` | A house with devices in it: GridLAB-D's house, written again in Rattle, and the judge that runs GridLAB-D beside it. [`STACK.md`](STACK.md) maps the rest of the chain, from the circuit to the country | Tested against GridLAB-D 5.3.0. Proved memory-safe only, as the twin is |
| `homelaw/` | The house's mathematics: the closed form solves its two equations over the real numbers, and its heat ledger holds over any interval. [`home/MATH.md`](home/MATH.md) | Proved, with no axiom |
| `devices/` | The micro-inverter, with a source for each figure | |
| `papers/`, `requirements/`, `materials/` | The facts of the device's box, label, declaration and repair guide; what the class asks of it; what it is made of. `papers_build/` and `checks/` read them | Tested, or a check that they are in step |
| `results/` | What the stations gave for it: the verdicts, the board and the factory files. Don't order it | |
| `film/` | One viewer from a part to a feeder of 1,024 homes, played from saved runs, and the film drawn from it | Tested. The writer of its scene is proved memory-safe only |
| `outcomes/` | What each check, score and instruction is for: 259 rows, each an outcome, a stand-in, a law or a habit. A new score names its outcome first | Tested |
| `measures/` | 33 neutral counts of a net list, a board and a program, for an agent to ask for. None is scored | Tested |
| `scale/` | A trial of how to cut a feeder's run, and the made feeder that `film/` uses | Tested |
| `runview/`, `runs/<id>/` | One run's result: its request, its traces, and one page from the score down to each part, net, test, trace and gram | Proved in Rattle: the composite, the bundle and the page's guard. The page's own code is JavaScript |
| `example/` | A switched 120 V, 15 A outlet, drawn as an agent would | Tested |
| `tests/` | What the server has to refuse and has to accept, whether KiCad agrees, and whether Rattle refuses planted bugs | Tests |
| `rules.json` | Where each number in the rules comes from | |

Read `board/specs/` and `circuit/specs/` to know what "passes" means. That is the part a person has to agree with: a wrong specification still proves.

## Units

| Quantity | Unit | Why |
|---|---|---|
| Length | whole nanometres | KiCad's own unit. 1 mil is 25,400 nm exactly |
| Current | milliamperes | |
| Voltage | microvolts | An input of a metering chip can have a limit of tens of millivolts |
| Resistance | milliohms | |

The tools take millimetres, volts, amperes and ohms as exact decimals, and refuse a number with more digits than the unit holds. Nothing is rounded, and there is no floating point.

## A part

A part is one chip in one package, keyed by the numbers on the package. For each pin it says the name, what the pin does, the voltages it can stand from its own ground, and which side of the part's insulation it is on. It has to name its source, such as a datasheet and page. Every pin has to be mentioned, and a pin that is left open has to be left open on purpose.

## What sizes the copper

For each net with copper, the board has to show an area of the schematic round it that only fuses feed. The ratings of those fuses, added up, are the most that the net carries, and its tracks, its plates and their joints have to be wide enough for that. The server works out the area, and the proved crate checks it. So two fuses that share a neutral add up, and a load or an earth can't be left out: the server links every net that a part joins, unless it is a capacitor or a resistor of 1 kilohm or more.

A battery is a source like the mains. A part type says that it is a battery, or the connector that one plugs into, with `battery: true`. Its supply and its return then have to be on nets of the `battery` kind, and each of those needs a fuse, before and after a switch or a coil. The current is followed into every net that the battery's parts join, so low-voltage copper behind the fuse is sized by it too. A battery on low-voltage nets is refused by name, and so are battery nets with no battery. The class of a battery net stops at 60 V and is insulated from the mains, so a pack above that, or one that stands on the mains side, can't be drawn here yet. Nor can one with more than 20 A of fuses, where the copper table ends: about 1 kW at 51 V. What a transistor passes to a low-voltage net isn't followed, unless a path says that it joins the two. A part type that is a battery and doesn't say so is taken at its word.

On such a net a via is refused, because nothing here says how much a hole's wall carries. The current has to stay on one face between two pads, or pass through a pad that is itself as wide as the net needs. A net can also state its amperes, where a converter and not a fuse sets them. That is a claim, like a stated voltage.

A net can ride on a net that moves, as a gate driver's supply does. Two nets that stand on the same one may lie 0.25 mm apart, and each keeps its full distance from every other net. The distance between the mains and the insulated side never gets less by it.

## What "proved" means here

If the code in `board/` or `circuit/` says yes, the board or the circuit meets the specification, for any input and not only for those we tried. That rests on these:

- **Our specification.** About 980 lines in the four `specs/` folders. A wrong one still proves.
- **Rattle.** It is a research preview: not maintained, not audited, and for x86-64 Linux alone. Its [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) says what it trusts. Its front end, which turns source into the form that the proofs are about, is known to get some programs wrong without a warning. No person has read its proof checker's kernel line by line.
- **Kirchhoff's law.** We prove that only fuses feed an area of the schematic. That the copper in it then carries no more than those fuses add up to is an argument, and isn't proved.

**The proofs run one way.** They say that a board which passes keeps the rules. They don't say that a board which keeps the rules passes. We built a version that refuses every board, and Rattle proved it. So whether a good board gets through is only tested, as the next part says.

The server is proved to have no undefined behaviour. That it hands the checks what the agent drew, and releases only what they accept, is tested.

## Misses and false alarms

A miss is a bad board that passes. A false alarm is a good board that is refused. Every score here is 1, less the share of misses, less the share of false alarms, and never under 0. So a checker that refuses everything scores 0, and one that accepts everything scores 0 too.

| Test | Good | Bad | Misses | False alarms | Score |
|---|---|---|---|---|---|
| `score_limits`: two pieces of copper exactly at their limit, and 1 nm closer | 128 | 62 | 0 | 0 | 1.000 |
| `score_shapes`: random pairs near their limit | 1,000 | 1,000 | 0 | 1 | 0.999 |
| `score_boards`: the example turned, mirrored and moved, and with one fault put in | 36 | 52 | 0 | 4 | 0.889 |
| `score_nudged`: the example with mains plates nudged at random | 300 | 300 | 0 | 0 | 1.000 |
| `//planted:proofs`: harmless changes to the proved code, and bugs in it | 13 | 31 | 0 | 2 | 0.846 |
| `kicad.py`: tracks on either side of where the server draws the line, judged by KiCad | 17 | 13 | 0 | 2 | 0.882 |

The four `score_` sets are tests in `//server_tests:tries_test`. Their labels don't come from the server. They were worked out apart from it, from the distances, widths and joints, and are recorded with each board, and `server_tests/src/label.rs` works each one out again. A good board that is turned stays good. They do rest on our reading of the rules. The version that refuses every board scores 0 there. No such score covers the wiring and voltage checks yet: the refusals' tries have one good schematic, and the score sets have a few faults of that kind.

These false alarms are known:

- **Corners.** Where a 45 degree track ends near a plate's corner, the check can ask for 0.031 mm more than the distance. Of 300 tracks refused within 0.01 mm of where the server draws the line, 17 were refused for this.
- **Holes.** Copper on a fused net that only a part's hole joins to its pad is refused, even where it carries nothing.
- **KiCad's rounding.** One of its two is a corner. In the other the gap is 0.2497 mm where the rule is 0.25, so the server is right, and KiCad lets it go.
- **Code.** Two of the harmless changes break a proof that we wrote by hand. That costs somebody a proof to mend.

## What it doesn't know

- The pinouts, the limits, the kinds of the nets and the stated voltages are claims. A wrong one passes.
- A path that a part joins counts as closed, with no drop. An inductor's or a relay coil's kick isn't worked out: a net with an open drain and a coil needs a stated voltage.
- An input draws no current. A pin that can be an input or an output counts as one that sets a level, though a processor lets go of it while it starts.
- A hole through a plate takes copper away, and the width check doesn't see that. A pad's own size is compared with its current only where the current passes through it to other copper.
- Insulation made of two resistors in series across the barrier is refused, though a standard can allow it.
- A supply made from a capacitor in series with the mains is refused: its copper has no fuse's current to be sized for.
- The table has distances for one class of test board, and no altitude, pollution or coating.

## Build and test

You need a built copy of [Rattle](https://github.com/anthropics/rattle) in a folder beside this one, so that `../rattle/rattle` exists. We used commit `3237c149`. Its compiler needs about 32 GB of memory and took us a bit over 3 hours to build, once. `MODULE.bazel` and `.bazelrc` hold the path.

```bash
bazel build //board //circuit //units //control //server //twin
```

A build of a crate is the verdict on it: it fails if one proof is missing. While you work, `bazel run //board:board.dev` gives the same answer about our own code in seconds, without the last checks.

```bash
bazel test --disk_cache=$HOME/.cache/kirchhoff-disk-cache //server_tests:tries_test //server_tests:pipe_test
```

This tries what an agent might get wrong, each refused by name, and scores the checks on the four sets above: in process, on the server's own session, and through the built server over its pipe. `server_tests/README.md` says what each checks.

```bash
bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //board:board.dev //circuit:circuit.dev //planted:proofs && bazel-bin/planted/proofs
```

```bash
python3 tests/kicad.py bazel-bin/server/server 40
```

`tests/kicad.py` needs Docker and the image `kicad/kicad:10.0.9-full`. It has no network in the container.

## Use it

```bash
bazel build //server //example:switched_load
bazel-bin/example/switched_load bazel-bin/server/server /tmp/switched-load.jsonl
```

This draws the example, one call at a time, as an agent would, and writes the picture and the KiCad files beside the log. Its calls are [`server_tests/given/example.json`](server_tests/given/example.json). `bazel test //example:switched_load_test` draws it into a folder of the test's own. To let an agent draw, give its host this command as an MCP server over standard input and output:

```bash
bazel-bin/server/server my-board.jsonl
```

Every accepted edit is one line of that file. Opening it again replays the lines through the same checks.

## Why Kirchhoff

In 1845 Gustav Kirchhoff turned 21, still a student in Königsberg. That year he wrote down the two laws that every circuit obeys: the currents into a joint add up to the currents out of it, and the voltages round a loop add up to nothing.

Most people stop there. He didn't. In 1858 he showed how the heat of a chemical reaction changes with temperature, by keeping account of the heat that goes in and the heat that comes out. Then, in Heidelberg with Robert Bunsen, he held substances in a flame and read the coloured lines in its light. Each element has lines of its own, so the light names what is burning. They founded spectral analysis on that, and it showed them two elements that nobody had known: caesium in 1860 and rubidium in 1861.

The same lines, seen dark in sunlight, led him to his law of thermal radiation. At a steady temperature a good absorber is a good emitter, in exact proportion. To say it cleanly he needed a body that absorbs everything, and in 1860 he gave it the name that physics still uses: a black body.

One idea runs through all of it. Things balance. What flows in flows out, and what a body takes in it gives back. Kirchhoff wasn't only a circuit man. He was a bookkeeper of energy, and this project tries to work in that spirit: add up what comes in and what goes out, and don't accept a design until the books balance.

Sources: [MacTutor biography](https://mathshistory.st-andrews.ac.uk/Biographies/Kirchhoff/), [Gustav Kirchhoff on Wikipedia](https://en.wikipedia.org/wiki/Gustav_Kirchhoff), [German Patent and Trade Mark Office](https://www.dpma.de/english/our_office/publications/milestones/greatinventors/gustavrobertkirchhoff/index.html). MacTutor dates the term "black body" to 1862. It is in his paper of 1860, and Newton had used the plain words in 1704.

## Questions, faults and changes

Open an [issue](https://github.com/PLUGS-Alliance/Kirchhoff/issues). The most useful one names a design that passes and shouldn't, a design that is refused and shouldn't be, or a figure whose source is wrong. Start with [`GAPS.md`](GAPS.md): it lists what we know is missing. Some files cite `PLUGS-Alliance/plugs`, where PLUGS keeps its records. That repository is private. What a check needs from it is copied into [`requirements/`](requirements/), with a hash of the file that it came from.

## Licence

[Apache 2.0](LICENSE). Copyright 2026 PLUGS Alliance Canada. The code was written by Claude, an AI model, for PLUGS Alliance Canada. KiCad's file format comes from its public documentation, and no KiCad code is in here.
