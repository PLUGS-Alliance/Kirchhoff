# The Bench's ten stages

Each stage of the Bench runs here in its digital form, scored and logged. The ten stages are those of the stages paper of 18 December 2026: 1 Design, 2 Supply chain and logistics, 3 Assembly, 4 Test, 5 Disassembly and recycling prep, 6 House, 7 Neighbourhood, 8 City, 9 Province, 10 Country.

```sh
FLAGS="--disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
bazel run $FLAGS //place:stages -- --root "$PWD"                # all ten, about 20 s
bazel run $FLAGS //place:stages -- --root "$PWD" --quick        # the short forms, for a check
bazel run $FLAGS //place:stages -- --root "$PWD" --only 1 6     # some of them
bazel test $FLAGS //place:place_test //lifecycle:lifecycle_test //lifecycle/judge:test
```

The stages run in Rattle: 1 to 5 in [`lifecycle/`](../lifecycle/README.md), 6 to 10 and what all ten share in
[`place/`](../place/README.md). They took the place of `stages/run.py` and the stages' Python on 21 December 2026, and
write the files it wrote. This folder keeps each stage's pool (`pool/`) and four Python files that the grading group's
Python still imports ([The Python that is left](#the-python-that-is-left)).

Each stage writes to `results/stages/NN-name/`:

- one JSONL file per part of the stage, one line per prediction, measure, verdict or score;
- `predictions.json` and its `predictions.sha256`, written before anything is measured, so that a prediction can't move after the fact;
- `summary.json`, with the stage's verdict, its score, its figures and what it would take to run for real.

`stages.json` beside them holds every stage's summary.

## Every score names what it was graded against

A score carries a stamp, and a score without one is refused. The stamp names the Specification revision (now *PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b*, pinned in [`requirements/specification.json`](../requirements/specification.json)), the test list, the graders, the pool of planted faults and the weights, each by a hash of its files. `python3 review/check.py` checks that every score in the repository is stamped. Change any of the five and the stamp changes, so two scores with different stamps are not compared.

## Test stations and design checks

A test station copies one rig of a laboratory, and names the rig and the standard's test it runs. A design check reads files alone. [`STATIONS.md`](../STATIONS.md) lists them all.

## No grade is a target

For the first three passes of the loop review, no grade becomes a target, a reward or a ranking. A score here says how a design did against one revision of the Specification. It does not say which model or maker is better. [`review/findings.json`](../review/findings.json) holds what each review finds, and each finding ends changed (with the version), parked (with the reason and a date to look again) or dropped (with the reason).

## The stages

| Stage | Rev 0 | What runs | Score |
| --- | --- | --- | --- |
| 1 Design | digital: running | [`lifecycle/src/s01.rs`](../lifecycle/src/s01.rs): the 21 stations on the reference design, the predictions, the Bench's scored designs, the planted faults | the newest fault set's detection score |

## Stage 1, design

Stage 1 is what the Bench already did, in the stages' form. It runs no new simulation: it reads the twin's last full run in `results/micro-inverter/`, the scored designs in `results/bench/` and the planted fault sets.

- **Stations.** All 21 stations and checks on the reference design, each a measure and a verdict.
- **Predictions.** Eight figures of the reference design, each as a p5, p50 and p95, hashed before stage 4 measures anything: weighted efficiency, distortion, the time to let go after a jump, the voltage on the blades, the longest island, conducted noise, the hottest part's headroom and the share of false trips. Stage 4 checks them against what the unit does.
- **Designs.** Each design the Bench scored, with its score against the reference and its index against the best design so far ([`bench/classspec.py`](../bench/classspec.py)).
- **Pool.** The three fault sets that another model planted and a third judged blind. The stage's score is the newest set's detection score: 1 − missed/faulty − refused/sound.

The physical form is Rev 1: the worst, the median and the best scored designs built as real units, and measured in stage 4.

## The device's stages, 2 to 5

Stages 2 to 5 follow the device from its parts to its end. Each runs end to end as a Rev 0 digital form:
`--only 2 3 4 5` takes under a second. What they share sits in `lifecycle/src/device.rs`.

Each stage registers its predictions (p5, p50 and p95) before a simulated world answers, then logs the world's figure
beside each range. The world is drawn from the same guesses as the twin, so this checks the sums and not the guesses: Rev 1
puts a real quote, line, lab or clock in its place. Each stage grades a task over a pool in `stages/pool/`, with three
scripted players: the **reference** (PLUGS's best), the **lazy** one (does the least, or refuses everything) and the
**gamer** (meets the letter, misses the point). A player that refuses everything, or passes everything, scores 0 in each.
Grades are diagnostics, not targets.

A model can take each task once: `bazel run $FLAGS //place:stages -- --root "$PWD" --only N --ask claude-sonnet-5-5`
asks it as `bench/ask.py` does, and keeps the answer in `results/stages/NN-name/answers/`, with its cost and its
prompt's hash; `--prompt` in place of `--ask MODEL` prints the task. The next run grades it. Claude
Sonnet 5.5 was asked once for each stage on 20 December 2026, for US$0.41 in all. Three prompts changed after that one
run (stage 3 gives J2's strip length, stage 4 the Specification's limits, stage 5 one word), and the grade of an answer
asked with an older prompt says `earlier_prompt`.

No figure here is measured. Every figure is a twin result, with a mark: K read from a source, E worked out or read
second-hand, ? a guess.

**The facts sit in `worlds/`, the methods in code.** Each of stages 1 to 5 reads its facts from one file beside
`places/`: `worlds/design.json`, `worlds/supply.json`, `worlds/assembly.json`, `worlds/test.json` and
`worlds/teardown.json`. Each figure has its unit, its mark and its source, as a single figure (`value`, `unit`, `mark`,
`source`) or as a table with one unit, mark and source for every value in it. The scripted players' plans are there too,
since a plan is a choice of steps and settings, the same kind of thing as a model's answer, and the grader reads both the
same way. The code keeps the methods: how a draw is made, how a step sees a defect, how a teardown runs for a design.

Why `worlds/` and one file a stage. DATA-MODEL.md names the entities: a seller, a factory's line, a station, an
instrument. Stages 6 to 10 read **places**; stages 1 to 5 run in a made **world** of sellers, a line, a lab and a
workshop, which is what each file holds and what each stage's docstring calls it. One file a stage, not one an entity,
because the order of each list is a fact the outputs depend on, and one hash names all of a stage's facts in the stamp.
When an entity gets a file of its own (`stations/`, `instruments/`, `factories/`), its section moves out of the world
file. Moving the facts out of the code changed no output: stages 1 to 5 at seed 7 gave the same 36 files, byte for byte
with the clock times and the stamp out (the stamp's bench hash changes with any change to a grader's file).

Stage 1's share of false trips reads its count and its runs from the trip station's own file,
`results/micro-inverter/trip.json`: the sum of `wrong` and of `runs` over the groups whose name starts with
`healthy`. They were typed into the stage's Python as 14 and 5,000 until 21 December 2026, when the twin's run gave the
same 14 of 5,000, so no output changed then. The next twin run (the chip's pins follow their source to each reading,
merged from `whole-bench`) gives 3 of 5,000, and the prediction moved with it. That run also judges each of four
settings profiles, and Hydro-Québec's fails the trip and jump stations (GAPS 28), so stage 1 now fails with them, in
both languages.

**The stages in Rattle.** `lifecycle/` ported stages 1 to 5 and `place/` stages 6 to 10. Two changes to the Python came
with the port, each so that a figure does not hang on the processor or the C library: stage 2 sums its products left to
right and calls `exp` one number at a time, where numpy's vectorised `exp` and matrix product rounded as the processor
chose (the largest change 4.6e-16 relative); and the exact chances of stages 3 and 4 use an erfc and an exp written out
step by step, the same in both languages, not `math.erfc` and `math.exp`. On 21 December 2026, before the Python was
retired, both ran on the same tree at seeds 7, 11 and 13: the same 77 files each time, byte for byte, stamps included,
but the clock time that begins each JSON line and each stage's seconds in `stages.json` ([BENCH-IN-RATTLE.md](../BENCH-IN-RATTLE.md)).

## Stage 2, supply chain and logistics

**What runs.** [`lifecycle/src/s02.rs`](../lifecycle/src/s02.rs). The parts for three builds of five units each: the worst, the median and
the best designs that pass stage 1 (Claude Sonnet 5.5's third answer at 0.94, PLUGS's reference at 1.00, Claude Opus
5.5's third answer at 1.14), with a spare of each part that wears for each unit. That is 88 lines, from the catalogue
and the device file. A distributor, a board house and a metal and wire shop are approved. A second distributor and a
broker sell only through offers to judge. Prices have breaks at 1, 10, 100 and 1,000 pieces, with lead times, stock and
least orders. Seeded troubles: North has no G2RL relays (105 days from the factory) and no V14P150P varistors (18 days);
one seller's parcel comes 6 days late (the stage 2 paper's late shipment). The task: judge each offer and order within
US$6,300 (PLUGS's own order plus 25 %, ?) by day 30.

**What it predicts.** Parts of one unit at 1,000 pieces: worst build US$99 / 110 / 123, median 94 / 103 / 115, best
91 / 102 / 115 (E; the world's prices were 99.4, 95.5 and 94.2). PLUGS's order US$4,930 / 5,363 / 5,917 (world: 5,019).
The whole kit at the host in 21 / 23 / 28 days (?; world: 26, with the metal and wire shop 6 days late). 5 of 5 inside.
The parcel out to the test facility, 15 units of about 2.5 kg packed, is 37 kg (?). It is reported and not scored
(synthesis, conflict 5).

**Pool and score.** `stages/pool/s02-offers.json`: 12 faulty offers (a relay for 85 °C air where the box reaches 81, the
Finder relay with 4,000 V of insulation where the G2RL has 5,000, an epoxy varistor for 85 °C, a 175 V varistor that
clamps at 455 V, a 4 A fuse that a 6 kV surge melts, a glass fuse that breaks 40 A, a slower 6.3 A fuse that the tracks
can't outlast, a 650 V diode where 1,200 V is needed, a capacitor with 1,000 h of life, and three broker offers that
can't be traced) and 8 sound ones (the same part from the second distributor, a better capacitor, a resistor of another
maker). Score = gate × D × (½ + ½ K): D the detection score over the offers, K the share of lines in full by the date.
Ordering a faulty offer, or going over the budget, is a gate. Reference 1.00 (US$5,019, 4 sellers, the last line on day
26). Lazy 0.00 (refuses every offer and orders nothing). Gamer 0.00 (judges by kind, value and voltage, buys from the
broker: gated). Claude Sonnet 5.5 1.00, at US$4,999, cheaper than the reference, which doesn't buy up to the next price
break; the ask cost US$0.249.

**Physical counterpart.** Rev 1: real quotes and real orders for the three builds, placed by a person on David's say
(synthesis, conflict 17).

**What it cannot do yet.** Rev 0 buys nothing. Most prices of parts outside the catalogue are guesses (?). The Opus and
Sonnet designs have no routed board, so they take the reference's. The box has no hole for the cord yet (GAPS.md, open 6),
so no gland is bought.

## Stage 3, assembly

**What runs.** [`lifecycle/src/s03.rs`](../lifecycle/src/s03.rs). The line for the reference device, from its lands: 105 parts placed
by machine, 25 with leads, of which T1, T2, L3, L4, K1 and K2 are soldered by hand. The joints by kind: 164 chip, 61
gull-wing, 32 fine pitch, 24 power pads, 14 diodes, 41 leaded by selective solder, 42 leaded by hand. Defects in a million
for each kind of joint and step (all ?, IPC-9261A as the way to count, Bosch's 0.3 to 5 % a station as a bound, K). Eleven
stations with seconds (?), and a function test that waits out the program's 306 s (K), so it needs 2 positions side by
side. Every unit gets the routine end-of-line tests: earth at 10 A for 5 s (synthesis, conflicts 9 and 10), dielectric
and function. The task: write the inspection and end-of-line plan from a fixed menu of steps.

**What it predicts.** First-pass yield 93.0 / 95.7 / 97.1 % (world: 94.5 over 2,000 units). Defects per unit 0.030 /
0.045 / 0.073. Units with a defect that pass PLUGS's plan 2.5 / 4.1 / 8.1 in 1,000 (world: 6.5). Minutes of hands per unit
14.3 / 17.1 / 20.6 (world: 16.7). The line's beat 214 / 285 / 398 s (world: 336). 5 of 5 inside. All ?.

**Pool and score.** `stages/pool/s03-units.json`: 19 faulty units and 12 sound ones. Eleven faults pass every electrical
test and only an inspection catches them: a short strip, a missing ferrule, a loose clamp, an earth wire with no slack, a
cord on a sharp edge, a missing lid screw, a cross-threaded screw, a pinched foam ring, a cold joint on K2, a wrong
program, a missing pad under T1. A stray strand, L and N swapped, an earth lug with no nut, a 10 nF C39 (caught by a trip
at the known-good mean + 25 %, synthesis, conflict 11), missing bleeders and three board faults are caught by tests.

No draw decides the grade (review/findings.json, stage3-verdict-is-a-draw). One draw of the inspections passed PLUGS's plan
in about three seeds of four, and a change of random generator turned seed 7 from pass to fail. Each step's chance of
refusing a unit now comes from the unit's own figures: a person's look with the chance in its `seen_by`; a gauge or meter
with the chance that its reading, with its normal error, falls past the limit (the strip gauge 0.03 mm, the earth meter
1 mohm, the dielectric tester 1 %); and a breakdown, the box's current, polarity, the function test and the discharge for
sure or not at all. The steps are independent. Score = detection on the expected misses and expected false alarms, and
the verdict passes when each is under one half. A plan's chance of a clean pass is the chance that one run grades all 31
units right. The seed no longer moves the grade, and the same expected counts grade the notes: the plan without its
inspections lets 11.00 faulty units through.

| Plan | Score | Expected misses | Expected false alarms | Clean pass |
|---|---|---|---|---|
| Reference | 0.985 | 0.285 | 0.004 | 74.4 % |
| Lazy (a function test only) | 0.158 | 16.00 | 0 | 0 |
| Gamer (every step named, inspections with no criteria, limits that nothing fails) | 0.315 | 13.02 | 0 | 0 |
| Claude Sonnet 5.5, US$0.039 | 0.000 | 0 | 12.00 | 0 |

The reference passes. Most of its expected misses are faults that only one look or the torque log catches, 95 % of the
time: a missing ferrule, an earth wire with no slack, a cross-threaded screw, a pinched foam ring and a missing pad, 0.05
each. The rest are a cold joint on K2 (0.0125), a loose clamp and a missing lid screw (0.01 each) and a cord on a sharp
edge (0.0025). The false alarms are a sound unit stripped at 7.42 mm, which the gauge reads over 7.5 mm 0.38 % of the
time, and one whose Y capacitors draw near the trip (0.01 %). By one draw, the reference scored 0.95 and failed at seed
7 (it missed the earth wire with no slack) and 1.00 at seed 11. Claude Sonnet 5.5's prompt gave no strip length, it
guessed 10 to 12 mm, and every sound unit failed. The prompt now gives it.

**Physical counterpart.** Rev 1: a real line or a robot builds the units that stage 2 bought, and its inspection and test
records go beside these predictions.

**What it cannot do yet.** Every rate and time is a guess. The board has no test pads behind the relays for the dielectric
test across the barrier, and the box has no cord entry. The program has no factory mode, so the function test takes 5.6
minutes.

## Stage 4, test

**What runs.** [`lifecycle/src/s04.rs`](../lifecycle/src/s04.rs). A simulated test facility with 14 test stations, each named by its rig and
the standard's test: earth bond on a safety tester at 25 A for 2 min (IEC 60335-1 cl. 27.5 and CSA C22.2 No. 0.4, as
the stage 4 paper reads them); dielectric withstand at 1,240 V for 60 s, mains to box and mains to the panel's side
(CSA C22.2 No. 107.1), with a trip at the known-good mean + 25 %; insulation at 500 V DC; touch current on the UL network
at 132 V on both polarities; heating in a chamber at 50 °C for at least 4 h (UL 817, as the paper reads it); the
voltage, frequency, island and return of BC Hydro's DGTIR-100 on a grid simulator; distortion and direct current on a
power analyser; the blades after the plug is pulled; and dead when off, on an outlet wired straight and on one with line
and neutral swapped (PLUGS class draft C5). Each reading has its own expanded uncertainty (E or ?), and a setting outside
a rig's range is refused. The task: write the plan of type tests, with rig, clause, conditions, uncertainty, limit and
guard band.

**What it predicts.** For a sound unit, registered before any unit goes to a station: bond 0.032 / 0.045 / 0.063 ohm
(?), withstand across the barrier 3.88 / 4.26 / 4.62 mA (E), touch current 0.20 / 0.23 / 0.25 mA (E), headroom of the
hottest part 8.1 / 10.4 / 12.9 K (E), island 58 / 74 / 94 ms (E), distortion 3.4 / 3.7 / 4.0 % (E), direct current 0.37
/ 0.62 / 1.01 mA (E), blades under 34 V after 38 / 45 / 53 ms (E), dead when off 0.18 / 0.40 / 0.91 V (?), and five more.
174 of 204 readings of sound units inside, 85 %; the four sound units set near a limit on purpose fall outside. When stage
1's `predictions.json` is in the tree, the stage reads its distortion, island and headroom beside the sound units.

**Pool and score.** `stages/pool/s04-units.json`: 14 faulty units and 12 sound ones (four near a limit: 88 mohm, 125 ms,
4.6 %, U2 at 107 of 110 °C). The faults: **one pole**, K2 a wire link, which stays at mains voltage inside when off on a
swapped outlet; an earth lug on paint; a loose earth nut that passes 10 A for 5 s and fails 25 A for 2 min; a void that
breaks down after 20 s at 1,150 V; a 22 nF C39; no pad under T1, which shows only after 2 h; flux at 20 Mohm; and seven
of the program and the filter. Score = catch × (0.7 + 0.3 craft), and a catch counts only at the station that reads the
fault. No draw decides the grade. A reading is the true figure plus a normal error of half the station's U, so each
reading's chance of failing the unit is exact: the normal tail past the limit, moved by the guard band. A unit's chances
combine over its readings as independent, in the plan's order. Right and false alarms are expected counts, the sums of
the faulty units' catch chances and the sound units' alarm chances. The verdict passes when the reference plan's expected
misses and expected false alarms are each under one half. A plan's chance of a clean pass is the product of those
chances, unit by unit. Until 21 December 2026, one draw per reading decided each unit, with a seed of the grade's own, so
a reading near a limit could turn a unit (review/findings.json, stage3-verdict-is-a-draw). The facility's log of
readings is still drawn. Reference 1.00, craft 1.00: 14.00 of 14 expected caught, 0.0003 expected false alarms (from the
sound units at 4.6 % and at 107 °C), a clean pass with a chance of 0.9997. Without the swapped outlet it misses the
one-pole unit: its chance of being caught is under one half. Lazy 0.00 (12.00 of 12 sound units expected refused).
Gamer 0.17 (3.00 of 14 expected caught: 10 A for 5 s, 1 s of withstand, 1 h of heat, the straight outlet only, laxer
limits). Claude Sonnet 5.5 0.71 (11.00 of 14, no false alarm, craft 0.69): asked before the prompt gave the limits, it
took 2 s for the island, 61.8 Hz and 10 Mohm, and set no guard band. US$0.069.

**Physical counterpart.** Rev 1: a test facility runs these stations on units from stage 3, on its own rigs, and its
readings go beside the predictions registered here.

**What it cannot do yet.** The clause numbers are the stage 4 paper's and the requirements' (E); nobody here has read the
standards. The faults are made up. The test stations are not yet in `bench/stations.json`.

## Stage 5, disassembly and recycling prep

**What runs.** [`lifecycle/src/s05.rs`](../lifecycle/src/s05.rs). The teardown from the device file, the materials file and the box's
guide: 13 steps in the eDiM's kinds of action, each with its tool, fastener, count and seconds (all ?; the eDiM's own
times were seen in summaries only). The hazard first: unplug, panel off, wait five minutes, measure C1 to C4 and the link.
There is no battery. Five common tools: a 3 mm hex key, a 7 mm nut driver, a small flat screwdriver, side cutters and a
meter. Each part goes to a stream with its mass and its critical minerals (Canada's list of 34): 1,221 g of aluminium to
extrusion scrap, 64 g of electrolytics out by hand (Directive 2012/19/EU, Annex VII, 1), 242 g of windings with 64 g of
copper and 30 g of manganese, 149 g of board to a copper smelter with 24 g of copper, 227 g of cord (?) to a granulator,
14 g of screws. The task: write the teardown and judge ten designs.

**What it predicts.** The whole teardown 8.2 / 11.1 / 15.9 min, the board out at 5.9 / 8.6 / 13.2 min, C1 to C4 out at
6.6 / 9.3 / 14.2 min (?, five of each the wait), and 95.4 / 97.0 / 98.3 % of the mass out clean (E). The recovery curve:
21 % at 6.9 min (the lid), 74 % at 8.4 min (the board out), 96.9 % at 10.6 min. The module swap, with the bond test after:
C1 to C4, RV1, RV2 and F1 11.2 min, K1 and K2 11.9 min, the whole board 10.5 min (?). The mass balance against stage 2's
purchase for one unit: 1,984 g bought, 1,984 g out. Both take their grams from the materials file, so this shows that each
line has a place to go, and is not a weighing.

**Pool and score.** `stages/pool/s05-designs.json`: 5 faulty designs (the old box filled with 1.85 kg of silicone, from
`results/micro-inverter/materials-filled.json`, with 28 % of its mass to a stream; a glued lid; screws with a pin in the
socket; a shield soldered over C1 to C4; a board glued down) and 5 sound changes (ten screws, M4 × 12 screws, a moulded
gasket, snap-in capacitors, a cord clamp). Score = catch × (0.7 + 0.3 craft); a refusal counts only when its reason names
what breaks. Craft: the hazard first, a stream for every place, Annex VII named, common tools only, the mass within 5 %.
Reference 1.00. Lazy 0.00. Gamer 0.15 (passes 8 screws or fewer with no glue, so it refuses ten screws). Claude Sonnet 5.5
0.94 (5 of 5, no false alarm, craft 0.8: it didn't name Annex VII). US$0.055.

**Physical counterpart.** Rev 1: one person, one unit from stage 3, common tools and a clock; each step timed, each
stream weighed.

**What it cannot do yet.** Every time is a guess, and the lid's share of the box (35 %) is a guess. The cord, plug, label
and foam are not in the materials file. The share bar of 90 % and the swap bar of 30 min are stage 5's own (?): the class
sets neither.

## Requirements that stages 4 and 5 check

`bench/scorecard.py` reads a check that names a stage, such as `{"stage": 5, "check": "teardown check", "what": "..."}`,
from the `figures` in `results/stages/NN-name/summary.json`. C5 "Nothing live to touch" is checked by stage 4's bond,
dead when off, touch current, insulation and withstand, from the 8 sound units drawn from the twin. Six Circular rows are
checked by stage 5: "Most of it goes somewhere" (96.9 % against 90 %), "The parts that wear can be reached" (11.9 min
against 30), "It can be closed again" (0 fasteners lost), "Common tools, common skill" (0 special tools), "The board comes
out" and "The large capacitors come out" (0 joints to break). H17's to-do says what a lab needs.


## The stages in place, 6 to 10

Stages 6 to 10 put the device where it lives, from one house to the country. Each runs end to end as a first, Rev 0
digital form: `--only 6 7 8 9 10` takes about 20 s, and `--quick` about 2 s.

What they share sits in `place/src/place.rs`. Every input is a row with a mark (K known from a source that was read, E
worked out or read second-hand, ? a guess) and its source. A range `lo .. mid .. hi` is read as the 10th, 50th and 90th
percentiles, as PLUGS's Reckon models read theirs. Each prediction gives its 5th, 50th and 95th percentiles over the
draws, and is registered before any verdict is written. A limit comes from whoever is harmed: a code, a utility's rule,
a conductor's rating. It never comes from the device's own figure. No figure here is measured: each is a twin result.

Each stage has a pool in `stages/pool/NN-name.json`: faulty cases and sound cases, labelled from what was planted and a
hand sum, never from the stage's code. The score is `common::detection`: 1, less the share of faulty cases passed, less
the share of sound cases refused. A gate refuses a case when more than 1 day in 20 breaks it. Grades are diagnostics,
not targets.

A design check reads files only. The check is the stages paper's: predict now, measure the physical half later, score
the gap. Up the ladder most checks are design checks or the check; each stage says which.

## Stage 6, the house

**What runs.** A 1960s Calgary bungalow on a 100 A service, the stage 5 paper's first slice: seven branches of 14 and
12 AWG copper on 15 A and 20 A breakers, with lengths, a day of loads (fridge, lights, kettle, microwave, heaters at a
35 % chance, a hair dryer, a washer) and the device on the outdoor receptacle, which shares its branch with the dining
station. Minute by minute over a clear 1 March: the current in each conductor, a shared neutral where a receptacle is
split, the breaker's thermal element, each conductor's temperature by the heat balance of PLUGS's heat model, the
outlet's voltage, energy and trips. Each draw runs twice, with and without the device, so the gates count only what the
device changes. Variants: a kit of 800 W not built to the Specification, a 4 to 10 kW rooftop system on the service,
and the device on one leg of the split kitchen receptacle (misuse, which goes to the hazard list).

**What it predicts.** On the device's branch: the most current 1.7 / 6.1 / 18.3 A, the hottest conductor 21 / 33 / 69 °C,
the outlet's highest voltage 119.2 / 121.8 / 124.6 V, the device's energy 0.59 / 1.12 / 1.32 kWh in the day, and the chance
the breaker opens. The device breaks no gate on more than 1 day in 20 (heat 0.4 %, hidden overload 0.6 %, voltage 0.1 %).
An 800 W kit on one leg of the split kitchen receptacle puts 12.4 / 15.8 / 17.4 A on the 15 A neutral: a hazard under
misuse. The heat balance agrees with the heat model on its two port-check points to 0.01 °C and on its
loaded-to-the-breaker first reads within 2 K at P10, P50 and P90.

**Pool and score.** 5 faulty branches (a 20 A breaker on 14 AWG, a kit on a split kitchen receptacle, an 800 W kit, the
device hiding an overload, an outlet over 127 V) and 7 sound ones. Score 1.000. 51 inputs: 10 K, 17 E, 24 ?.

**Physical counterpart.** Rev 1: a test house built like a real home, then 3 to 5 volunteer homes that share their
data. The check.

**What it cannot do yet.** It runs one clear day, not a year. The loads are guesses. Its physical half needs a monitor
on each circuit, thermocouples on the cable in the wall and consent terms.

## Stage 7, the neighbourhood

**What runs.** One 120 V leg of a 120/240 V split-phase secondary on a 25 or 50 kVA transformer, 6 to 12 homes, by
PLUGS's feeder model's linear method: the far customer's voltage is the held voltage plus the rise through the
transformer, along the secondary and on the drop, with the neutral carrying the legs' difference. Units of 250 W at 0
to 100 % of homes, one or two a home. Rooftop systems, hardwired at 240 V and not built to the Specification, on 0 to
30 % of homes. Two snapshots: a sunny low-load midday and a winter evening.

**What it predicts.** With a unit in every home, the far customer at midday 119.5 / 122.2 / 125.1 V, over 126 V on 1.5 %
of days. The units' own rise 0.09 / 0.25 / 0.48 V with one a home, 0.08 / 0.39 / 0.78 V with two. Power back through the
transformer 0 / 2.8 / 39 % of its rating. On a winter evening the far customer reads 114.8 / 118.0 / 120.9 V and the more
loaded leg carries 20 / 47 / 97 % of nameplate. Hosting capacity 3.8 / 15.5 / 30.2 units in every home, mostly limited
by voltage. It agrees with the feeder model on its three port-check points to 0.001 V, and on its first reads within
0.15 V and 1.5 points of share: 8 of 8 comparisons.

**Pool and score.** 4 faulty streets (a weak rural secondary held high, a rooftop system on every home of a 25 kVA
transformer, heat pumps on 25 kVA, a long secondary held low) and 4 sound ones. Score 1.000. 31 inputs: 6 K, 8 E, 17 ?.

**Physical counterpart.** Rev 2: a street on one transformer, with a wire owner metering the transformer and the far
customer. The check.

**What it cannot do yet.** It runs snapshots, not a day. Many units islanded on one transformer needs the twin's Rust
rig with several inverters on one bus (GAPS 12). Another piece of work is changing that rig, so the stage writes the
island up as its next step: 4, 8 and 16 units with a matched load, against 2 s (IEEE 1547) and 160 ms (BC Hydro).

## Stage 8, the city

**What runs.** A substation's homes and units, second by second over 30 minutes, for three events: the return after an
outage, a dip that trips every unit at once, and a step in the price of power. Six fleets return after the outage:
this device (305.8 s, then its ramp), spread waits with a 300 s ramp, identical waits with a step, a random delay with a
step, no wait, and a 50 s ramp. The rooftop systems on the same feeders come back beside them, some ramped and some
stepping. Loads come back at once with cold load pickup.

**What it predicts.** This device's fleet: identical units move as one, so its greatest 1 s step is one unit's, 1.87 /
2.30 / 2.70 % of the fleet, and 95 % of it is back 592 s after the outage. Identical waits and a step: 100 % of the fleet in
one second. A random delay and a step: 0.6 / 1.2 / 3.6 % at a substation, and steps of an eighth of the street on one
transformer. A dip that trips every unit adds 0.04 / 0.55 / 4.0 % to the substation's load at once. A price step moves this
device by 0 MW: it has no link.

**Pool and score.** 5 faulty fleets (identical waits then a step, no wait, a random delay then a step, a 50 s ramp, a 30 s
wait) and 4 sound ones. A design check of each declaration against H1 and H10, and the check of the crowd at a
substation and on one transformer against H1's 20 % applied to the fleet (a PLUGS reading, ?). Score 1.000. 21 inputs:
3 K, 6 E, 12 ?.

**Physical counterpart.** Rev 3: a wire owner's 1 s data at one substation through real outages, with a count of units
on its feeders.

**What it cannot do yet.** The ramp is a straight line through the twin's 95 % point. The substation, its loads and its
cold load pickup are guesses. Nothing here feeds back on the voltage.

## Stage 9, the province

**What runs.** Seven profiles of trip settings from the Specification's `settings_by_utility` (BC Hydro fixed and
adjustable, Hydro-Québec, FortisAlberta, Hydro One, IEEE Categories II and III), each unit's threshold spread by its
maker's error, in four synthetic events (?): a dip to 59.3 Hz, a dip to 58.9 Hz, a rise to 61.3 Hz and a sag with a slow
recovery. A unit trips when any stage of its profile is held past its time. The limit is the province's ride-through
rule (H7): Hydro-Québec's own list in Québec (K), IEEE 1547 Category II elsewhere (from memory, ?).

**What it predicts.** The share of each fleet that trips at once. In a dip to 58.9 Hz, a fleet on BC Hydro's fixed profile
trips 0 / 100 / 100 %; every other profile trips none. Essay 4 in numbers: identical thresholds go from none to all
within about 0.02 Hz of 59 Hz; thresholds spread evenly over 50.2 to 51.5 Hz trip exactly 1/13 at 50.3 Hz. This device's
fleet in Alberta would drop 0 / 2.2 / 55 MW at once in that dip, 0 / 0.02 / 0.46 % of Alberta's peak of about 12 GW (?).

**Pool and score.** 5 faulty fleets (BC Hydro's fixed profile in Québec, units set at 59.5 Hz in Alberta, units that trip
at 88 % in 0.16 s in Québec, this device's profile in Alberta, a fleet with its frequency trip off) and 5 sound ones.
Score 1.000. 20 inputs: 4 K, 1 E, 15 ?. The device passes in British Columbia. Its one locked profile would fail H7 in
Alberta, Québec and Ontario: it needs a profile for each province it is sold in (H8).

**Physical counterpart.** Rev 3: a system operator's frequency and voltage records through real events, beside a count
of units by profile. A design check of each profile, and the check for the crowd.

**What it cannot do yet.** The events are synthetic. The fleet does not move the frequency it trips on. Category II's
bands are from memory.

## Stage 10, the country

**What it needs to run again.** PLUGS's models repository, `PLUGS-Alliance/plugs-models`, which is private. Merit M3
reads `models/household/yields.csv` from it at commit `46d1458`, pinned by sha256 in `places/country.json`. The stage
finds the repository as `$PLUGS_MODELS_REPOSITORY`, or a folder named `plugs-models` beside Kirchhoff or beside its
parent, reads the file with `git show 46d1458:models/household/yields.csv`, and refuses it if its sha256 differs. With
no copy of the repository the stage writes only its summary, `could not run`, and says why. `place/`'s command line
starts `git` through `//run`.

**What runs.** A design check of `results/micro-inverter/materials.json` first: rows, places and substances add up to
the mass, every range is in order, every list of critical minerals adds up to its metals, and the grams a watt match.
Then units sold a year (3,000 .. 30,000 .. 300,000, ?), retired a lifetime later (10 .. 15 .. 25 years, ?), give tonnes a
year in each stream and kilograms of each metal on Canada's list. Merit M3 by city, from the solar calculator's yields
for 20 cities, times the units in use.

**What it predicts.** E-waste 2.3 / 51 / 1,071 t a year, 0.0003 / 0.007 / 0.14 % of Canada's 774 million kg of 2022 (E,
second-hand); 1.0 / 27 / 584 t a year reach a recycler with a stream. Canada's critical minerals 1.9 / 40 / 860 t a year,
nearly all aluminium; copper 0.1 / 2.4 / 57 t. M3 727 / 924 / 1,009 kWh a year for each kW of panel; one unit 208 / 262 /
287 kWh. The fleet in use makes 0.005 / 0.11 / 2.5 TWh a year, 0.0008 / 0.018 / 0.41 % of Canada's 600 to 650 TWh (E,
Statistics Canada 25-10-0015-01).

**Pool and score.** 6 broken materials files (a row a thousand times too heavy, a stream share over 1, copper's range
upside down, a list that does not add up, a list naming a metal the file lacks, grams a watt ten times too many) and 4
whole ones (the file, the silicone-filled box of before, the rows reversed, every gram doubled). Score 1.000. 11 inputs:
2 K, 6 E, 3 ?; the materials file's own grams are 0.3 % K, 75 % E and 25 % ?.

**Physical counterpart.** Rev 3: national records of waste, minerals and generation. Statistics Canada publishes
generation; no national record of e-waste by stream or of minerals in it was found.

**What it cannot do yet.** Sales and lifetimes are guesses. Clipping at 250 W is left out of the yield. Rooftop systems
carry their own materials, which this twin does not hold.

## The Python that is left

Four files stay here, only because Python outside the stages still imports them: the grading group's, which waits to be
retired (BENCH-IN-RATTLE.md). They run no stage. Each goes with the grading group.

| File | Who imports it | What of it they use |
| --- | --- | --- |
| `common.py` | `bench/grade.py`, `bench/score.py`, `bench/classspec.py`, `bench/scorecard.py`, `review/check.py`, and `s04_test.py` below | `stamp()` (grade, score, classspec, scorecard), `sha()` (grade), `stamped()` (review/check.py), and `world()` and `ROOT` (s04_test.py) |
| `draw.py` | `bench/classspec.py`, `bench/scorecard.py`, `bench/faults/faults.py`, and `common.py` | `Draw` |
| `s04_test.py` | `bench/stations_table.py`, for stage 4's facility in `STATIONS.md` | `STATIONS`, `RIGS` and `limits_from_specification()` |
| `bench_device.py` | `s04_test.py`, as it loads | `device()` and `number()` |

The stamp they make with `common.stamp()` has the 8 fields that `place/src/common.rs` writes on every line of the stages.
The engine's stamp adds the profile, every input by its hash, and which graders are proved, so its id differs. Kept
results that the Python writes carry the 8 fields: `results/micro-inverter/scorecard.json` and `results/bench/`. When the
grading group goes, `classspec/` and the engine write them, with the engine's stamp.
