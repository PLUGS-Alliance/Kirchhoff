# The Bench loop: a model designs an inverter, and the twin scores it

A model gets a brief and a catalogue of 70 real parts. It answers with a list of parts and the nets that they join. A program
builds the circuit, runs it through the twin's stations, and gives a score. No person is in the loop, and the model has no tools.

```
bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //engine:score //engine:grade //ask //twin //circuit_stations/cli:stations
bazel-bin/engine/score bench/reference.json OUT                     PLUGS's reference, which sets the index of 1
bazel-bin/ask/ask MODEL OUT --reference REF/score.json              one answer, scored
bazel-bin/ask/ask MODEL OUT --reference REF/score.json --rounds 3   the model sees its verdicts and tries again
bazel-bin/engine/grade devices/micro-inverter.json OUT              a whole device file, through the twin's stations
bazel-bin/circuit_stations/cli/stations devices/micro-inverter.json OUT   the circuit stations alone, for a whole device file
```

Run them from the repository's root. They need Docker with KiCad's image (ngspice runs in it, with no network).
The engine (`engine/`, [ENGINE.md](../ENGINE.md)) took the place of `score.py`,
`grade.py` and `mcp.py` on 21 December 2026, `ask/` of `ask.py`, `circuit_stations/` of `stations.py`, `deck.py`,
`judge.py` and `solve.py`, `gates/` of `small.py`, and `spec/` of `spec.py`. No Python is left in `bench/`.

## How a design is scored

1. **Can it be built?** Names, pins, amounts, one circuit per phase, nothing that joins the panel's side to the mains' side.
2. **Is it complete?** `functions.json` has the functions that a device of this class needs, and `gates/` reads it. It looks for a part for each one, in the right place, with a fit rating. Some of them are musts: without a fuse or the relays, the score is 0, also when the simulation runs well. The others are information since version 2: the stations measure what each part is for. One safety row still counts: a part across the line ahead of the fuse takes 5 % off.
3. **Hard limits.** Each station is a gate. One failed station makes the score 0.
4. **Figures of merit.** Energy lost (35 %), the least margin on a hard limit (20 %, and for noise the share of the voltage), the headroom under the greatest temperature (15 %), price (15 %), mass (15 %). Each one is a ratio to the reference, held between 1/3 and 3. The index is their weighted geometric mean.
5. **Score** = safety x index, where safety is what that one row leaves: 1, or 0.95. The weights are a placeholder, and PLUGS has to set them.

This is **version 2** of the scoring, since 22 December 2026. [`outcomes/VERSION-2.md`](../outcomes/VERSION-2.md) says what changed and why. Each score carries its `bench_version`. A score of version 1 stays as it is and is never set beside one of version 2.

`progress` is the share of the stations that a design passes. It is a diagnostic and not a score.

## The scorecard

```
bazel run --disk_cache=$HOME/.cache/kirchhoff-disk-cache //classspec:scorecard -- results/micro-inverter
```

It writes results/micro-inverter/scorecard.json, and the viewer shows it. With `--check` it writes nothing and fails if
the kept scorecard is not what its files make now; `bazel test //classspec:scorecard_live_test` runs that.

It scores nothing itself. It puts three things side by side, each with the run that it's from:

1. **Each design**: its gates, what is missing, and what each figure of merit adds. For the first on the list: 1.024 for loss, 0.930 for margin, 1.179 for heat, 1.010 for price and 1.005 for mass, which multiply to 1.14.
2. **The twin itself**: how many planted faults it let through, and which station caught each. This qualifies every pass. Of the newest 28 faults it let 5 through, so the true share can be anywhere from 8 to 36 % (95 %, Wilson). It also refused 4 of 15 sound changes.
3. **Each requirement** of the class, from [`requirements/`](../requirements/README.md), for Safe, Secure, Connected and Circular.

The weights are a placeholder. Over 20,000 other sets of weights, drawn at random, Claude Opus 5.5's third answer comes first in 84 % and the reference in 16 %. Opus has the better figure on four of five, and the reference has more margin.

| Station | What it asks | How |
|---|---|---|
| stage | does the transformer empty in each period? | by hand formulas |
| ratings | steady currents and voltages beside each sheet | by hand formulas |
| loads | distortion, power, losses and peaks at 25 to 100 % | ngspice, each switching period |
| surge | 1, 2 and 6 kV between the blades from the standard's generator (IEC 61000-4-5, 2 ohm), and whether the fuse outlasts it | ngspice |
| closing | the rush when the contacts close, at six moments | ngspice |
| weld | does the link tell a welded contact from a sound one? | ngspice |
| sensing | does the chip read the mains while the relays are open? | ngspice |
| unplugged | the voltage between the blades 0.1 s after the plug is out, also with one relay welded | ngspice |
| noise | 150 kHz to 5 MHz beside the limits for homes | ngspice and a Fourier transform |
| broken | each power part fails shorted: does the fuse melt, within what it can break, before the tracks do? Each resistor of the bleeder fails open: are the blades still under 34 V after 0.1 s? | ngspice, and the fuse's and the copper's I2t |
| trip | 5,104 islands, bad mains and healthy events | the twin's own rig, with the real control code |
| heat | each part at 50 degC and full load | an estimate, set by the twin's heat station on one board |

One more station judges a whole device file. The brief doesn't name it, so no hand-in is judged by it. (`broken` was the other one until version 2.)

| Station | What it asks | How |
|---|---|---|
| small | the control board: does each order of the program come to its switch, and each reading from what it stands for? Does each ground lead home, does each supply have a source with enough voltage, does each transistor stand what it sees when it lets a coil go, does each divider stay inside the chip's range? | by rules |

## What it said on 20 December 2026, under version 1

Four models answered the brief, and each could try again twice. The designs and every verdict are in [`results/bench`](../results/bench).

| Design | Score | Complete | Stations that fail | Cost of its answers |
|---|---|---|---|---|
| Claude Opus 5.5, third answer | **1.14** | 100 % | none | US$1.08 |
| PLUGS's reference | 1.00 | 100 % | none | |
| Claude Sonnet 5.5, third answer | **0.94** | 100 % | none | US$0.43 |
| Claude Fable 5.2, third answer | 0 | 100 % | closing at the peak 32.4 A of 30, noise 0.6 dB over | US$2.91 |
| Claude Haiku 5.5, third answer | 0 | 95 % | five stations | US$0.03 |
| The inverter before its relays | 0 | 69 % | surge, unplugged, noise, heat, and three that could not be run | |

No first answer passed. Read the order of the models with care: each has one run, and the harness was mended while they answered.

These three were scored again after the control code changed on 20 December. Every hand-in gets the same code, and the new one ends an outage sooner: the reference's longest went from 148 to 73 ms. That gave the reference more margin, so Opus went from 1.22 to 1.14 and Sonnet from 1.02 to 0.94. The designs with a score of 0 weren't run again, for each fails a station that doesn't depend on the code.

Sonnet had 1.31 until the margin under the noise limit counted. Opus gains most on heat, where its ratio is at the cap of 3.

## What a score doesn't say

- The hand-in is the power circuit. The control board, the program and the layout are given. A resistor in series with a gate is on that board already, so one in a hand-in is left out, and the score's file says so.
- The loss is that of the power circuit and the filter. The relays' coils (0.8 W for two) and the control board (about 1.7 W) are left out. They are the same for every hand-in with two relays of 400 mW.
- Heat is an estimate, for a hand-in has no board. Noise ends at 5 MHz, for the layout decides above that.
- A part across the line ahead of the fuse, such as the surge absorber, can fail shorted with nothing to stop the current but the home's breaker. The Bench takes 5 % off and doesn't measure it. PLUGS has still to decide that rule.
- The 34 V after 100 ms is the Specification's limit for a sound device. The Bench holds it with one part open too. Nobody has read yet whether a standard allows more after a fault.
- There is no model of avalanche. A voltage past a rating means "past its rating", and not "destroyed".
- The designs of 20 December 2026 were made from a brief that didn't say that a relay also has to close at the mains' peak. One model's second design failed on that alone. The brief says it now.
- The box and its blocks are given too. The heat estimate was set on a box that silicone filled, and since 20 December 2026 the inverter's own box is one that opens and runs cooler. Every hand-in was judged the same way.
- No design has a score for Secure, Connected or Circular, for those lie in the box, the control board and the program, which are given.
- Nothing here was measured. `faults/` says how much the stations catch of what another model planted.

## Files

| File | What it is |
|---|---|
| `brief.md` | what the model is told |
| `catalogue/parts.json` | 70 parts with 942 figures. 708 were read on a sheet, 195 are estimates and 39 are guesses |
| `family.json` | a hand-in to a device file, and the sums that follow from the parts: [`family/`](../family/README.md) reads it |
| `functions.json`, `kinds.json`, `board.json` | the functions that a device needs, steady ratings and the control board's rules: [`gates/`](../gates/README.md) reads them |
| `circuit.json` | the circuit for ngspice and its verdicts: [`circuit_stations/`](../circuit_stations/README.md) reads it |
| `compare.json` | what [`compare/`](../compare/README.md) lays beside the circuit check |
| `last-night.json` | the inverter before its relays, as a hand-in |
| `classspec.json`, `scorecard.json` | the class specification and the scorecard, which [`classspec/`](../classspec/README.md) makes: each score beside the run that it's from, the twin's own score and the class's requirements |
| `faults/` | faults that another model wrote, and how many the stations caught: [`faults/`](../faults/README.md) is the program |

One score is made by [`engine/`](../engine/README.md) (`//engine:score`, `//engine:grade`), the loop with a model by
[`ask/`](../ask/README.md), and a score is kept in [`results/bench`](../results/bench) by [`keep/`](../keep/README.md).
What went wrong in this harness before is kept from going wrong again by the `#[test]`s of `family/bench`, `gates/bench`,
`faults/tests` and `classspec/bench`, by [`once/`](../once/README.md) and by `//classspec:scorecard_live_test`.
