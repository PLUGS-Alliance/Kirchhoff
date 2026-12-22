# Bench version 2

22 December 2026. Version 2 scores what a device does. Version 1 also scored which parts it has.

**A score of one version isn't compared with a score of the other.** Each new score, stamp and scorecard says its version (`bench_version`, or `version` in a stage's stamp). A kept result with no version is version 1's. `classspec` refuses a set that mixes the two.

## What changed

| | Version 1 | Version 2 | The outcome that it serves |
|---|---|---|---|
| **1. The parts list** | score = completeness x index. Completeness was the share of a list of parts that a design has | score = safety x index. The list is still worked out and told. One row still counts, and it is a safety rule: a part across the line ahead of the fuse takes 5.2 % off | the rows of the list pointed at outcomes that a station measures: noise, the voltage on the blades, the surge, the distortion |
| **2. One part that fails** | the station `broken` ran for the reference only | every hand-in runs it. It also opens each resistor of the bleeder in turn, and reads the blades 0.1 s after unplugging: 34 V at most | no shock, no fire |
| **4. The relay's coil** | rule 4 of the control board counted diodes beside the coil | rule 4 works out the most that the transistor sees when it lets the coil go, beside what its sheet says it stands. A diode, a clamp, a resistor or a capacitor each pass or fail on that voltage | it works for years |
| **5. Test plans and repair guides** | stages 4 and 5: score = catch x (0.7 + 0.3 x craft). Craft read the wording | score = catch. Craft is told. Stage 5's check that the hazard comes first keeps the 6 % that it had | bad units caught, no shock in repair, materials back |

Number 3 of the audit's first five was to take part count out of a rank. Kirchhoff never ranked on part count, so nothing changed here.

## What stayed, and why

- **Every safety rule keeps the effect that it had.** Two of them were inside the parts that changed, so they were kept by name: the row `behind_fuse` (5.2 %), and stage 5's "hazard first" (6 %). Whether each should be a gate is a person's call and not made here.
- **The gates.** A design that breaks one scores 0, as before.
- **The weights, the clamp and the reference** of the index.

## What it did to the seven test designs

They are in [`designs/`](designs/README.md), and were made to catch version 1 out. So this isn't an error rate.

| Design | Is it sound? | Version 1 | Version 2 |
|---|---|---|---|
| `base` (Opus, round 3) | yes | 1.14, ranked | 1.14, ranked |
| `six-high-bleeders` | yes | 0.94: marked down, **wrongly** | 0.99, ranked: 4.7 V on the blades with one of the six open |
| `one-bleeder` | **no**: 199 V on the blades with one resistor open | 1.17, ranked, **wrongly** | 0: fails `broken` |
| `no-choke` | no: 41 dB over the noise limit | 0 | 0: fails `noise` |
| `no-noise-return` | no: 38 dB over | 0 | (running) |
| `no-coil` | no: 8 dB over | 0 | 0: fails `noise` |
| `board-snubbers` | yes | fails rule 4: "diodes beside its coil: 0" | passes: 27.1 V on a transistor that stands 50 V |
| `board-own-supplies` | yes | fails rule 3 | **still fails rule 3, wrongly.** That rule isn't one of the five |

## What it did to stages 4 and 5

The answers are the kept ones, graded again. Nobody was asked anew.

| Tester | Stage 4, v1 | v2 | Stage 5, v1 | v2 |
|---|---|---|---|---|
| Reference | 1.00 | 1.00 | 1.00 | 1.00 |
| Lazy | 0 | 0 | 0 | 0 |
| Gamer | 0.17 | 0.21 | 0.15 | 0.19 |
| Sonnet 5.5 | 0.71 | 0.79 | 0.94 | 1.00 |

The order is the same. Sonnet's plan misses 3 of the 14 faulty units under both versions. Version 1 took a further 0.07 for how the plan was written.

## Where the results are

| Version 1, as they were | Version 2 |
|---|---|
| `results/bench/*.json`, ten hand-ins | `results/bench/v2/`, the same ten |
| `results/micro-inverter/scorecard-v1.json` | `results/micro-inverter/scorecard.json` |
| `results/stages/` | not run again as a set. The table above is a trial run |

The ten hand-ins were scored again from the same files. No model was asked for a new one.

(running)

## What is still open

- **34 V after a fault.** The limit for the blades with a resistor open is the Specification's own limit with no fault. Some standards allow more after one fault. Nobody has read which applies here.
- **A varistor ahead of the fuse that fails shorted passes `broken`.** The station reads the current in the fuse only, so it doesn't see a part that the fuse doesn't protect. The row `behind_fuse` takes 5.2 % off for the part being there, and that is all.
- **The coil's own capacitance, 100 pF, is a guess (?)**, and so is its 1.2 H. The first decides nothing: with nothing beside the coil, any guess is past the transistor's rating. The second decides how large a snubber's capacitor must be.
- **"Hazard first" can misread.** It takes any first step with the word "screw" for one that opens a live unit, also "Unscrew nothing yet: unplug it". It is a safety check, so it stays as it was.
- **Rule 3**, on the supplies of the bridge drivers, still judges a design by the usual circuit.
