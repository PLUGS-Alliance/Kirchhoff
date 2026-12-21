# place: stages 6 to 10 in Rattle

The Bench's stages 6 to 10, the device in place, ported from `stages/s06_house.py` .. `stages/s10_country.py`, and the
machinery that all ten stages share. Stages 1 to 5 are in `lifecycle/`, beside it. The binary `//place:stages` runs all
ten and writes `results/stages/`, `stages.json` included. It took the place of `python3 stages/run.py` and the stages'
Python, which were retired on 21 December 2026 once it had written the same files at seeds 7, 11 and 13.

```sh
FLAGS="--disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
bazel run $FLAGS //place:stages -- --root "$PWD"                         # the full run, into results/stages/
bazel run $FLAGS //place:stages -- --root "$PWD" --quick --out /tmp/stages-quick
bazel run $FLAGS //place:stages -- --root "$PWD" --only 4 --prompt       # stage 4's task, as a model is asked it
bazel run $FLAGS //place:stages -- --root "$PWD" --only 4 --ask MODEL    # ask it once; the next run grades the answer
bazel run $FLAGS //place:stages -- --root "$PWD" --device DEVICE.json --results FOLDER --out FOLDER   # another device
bazel test $FLAGS //place:place_test                                     # golden tests
```

The run is of one device: the pinned class's own, or the one that `--device` names. The device's class file
(`classes/CLASS.json`, classes/README.md) names the worlds, places, pools, fact files and results that the stages read;
the files named below are the micro-inverter's. A stage whose class lacks one of them could not run, and its summary says
which. `--results` is the folder of the device's own kept run, and is needed for a device that is not its class's own.
What a model is told in stages 2 to 5 still describes a 250 W micro-inverter, in the code of `lifecycle/`.

Two crates, as `spec/` has a core and an adapter:

| Crate | What it holds | Starts a program | Proved |
| --- | --- | --- | --- |
| `//place:place`, `src/` | the stages and what they share: the stamp, the log, the JSON writer, the draws, every decision, and the check of a pinned file's sha256 (`place::pinned`) | no; it reads the repository's own files | safe (memory, no overflow, no panic it does not mean); no functional contracts yet |
| `//place:stages`, `main/` | the command line; `git show COMMIT:PATH` through `//run` for a file pinned in another of PLUGS's repositories; and a stage's task for a model, `claude` started through `//run` (`main/ask.rs`) | yes | no: `//run` calls the C library |

Stage 10 needs PLUGS's models repository (private) for its yields: `$PLUGS_MODELS_REPOSITORY`, or a folder named
`plugs-models` beside the root or beside its parent. `places/country.json` pins the file by repository, commit, path and
sha256; the library refuses bytes whose hash differs, in the words the Python used, and the stage then writes only its
summary, `could not run`.

Each stage writes `results/stages/NN-name/`: `inputs.jsonl`, one JSON-lines file for each part, `predictions.json` with
`predictions.sha256`, `pool.jsonl` and `summary.json`. Every line carries the full stamp (`common.rs`): the Specification's pin, the limits, the requirement rows, the
graders with their sha256, the pools and the weights, as `stages/common.py` wrote them; and since 21 December 2026 the
engine's three more, in the engine's order: the profile (the specification's default, or `none: why` when the
specification can't be read), `inputs` (each file the stamp and the set-up read, by its full sha256, in the order read)
and `proved` (each grader of the kind `stages` in `engine/engine.json`, with its state, checked against its Bazel rule).
The `id` is the engine's: the sha256 of every other field. So the stages' stamp and the engine's are one shape, and
`loopcheck/` reads both the same way. `inputs` names the files read before the first line is written, not every file a
stage reads later: the stamp goes on every line, so it is made before the stage runs.

## Code holds methods, files hold facts

Following `DATA-MODEL.md`, the code here holds the equations and nothing of a place. The facts are files:

| Stage | Place file | Pool |
| --- | --- | --- |
| 6, the house | `places/house.json` | `stages/pool/06-house.json` |
| 7, the neighbourhood | `places/neighbourhood.json` | `stages/pool/07-neighbourhood.json` |
| 8, the city | `places/city.json` | `stages/pool/08-city.json` |
| 9, the province | `places/province.json` | `stages/pool/09-province.json` |
| 10, the country | `places/country.json` | `stages/pool/10-country.json` |

Each place file has `about`, `how`, `why_not_yet`, `inputs` and `tables`. Each input is a value, or a range
`lo .. mid .. hi` read as its 10th, 50th and 90th percentiles, with its unit, its mark (K known, E estimated, ? a guess)
and its source; `device` takes the figure from `devices/micro-inverter.json`, and `rule` from the Specification's rules
under its default profile (`requirements/limits/micro-inverter.json`, read through the Specification port by the
binary). The rules left the device file when the limits moved (whole-bench, c553432): a device
file says what the device is, and its limits are the Specification's. Each summary names its place file by path and
sha256 in `place_file`. The marks today:

| Place | Inputs | K | E | ? |
| --- | --- | --- | --- | --- |
| house | 51 | 10 | 17 | 24 |
| neighbourhood | 31 | 6 | 8 | 17 |
| city | 21 | 3 | 6 | 12 |
| province | 20 | 4 | 1 | 15 |
| country | 11 | 2 | 6 | 3 |

A range is drawn by `place::split`: a split normal with sigma `(mid - lo) / z90` below the median and `(hi - mid) / z90`
above it, z90 = 1.2815515655446004, cut at `low` and `high` (a draw past a cut is set to it); `log` draws it in the
logarithm. Random numbers come only from the Draw port (`draw/`), one salted stream for each part of a stage, so a part
can be rerun alone.

## The stages

### 6, the house (`s06.rs`)

A 1960s Calgary bungalow on a 100 A service, the stage 5 paper's first slice, built by hand: 7 branches, each a radial
line of segments from the panel, minute by minute over a clear heating-season day (1440 minutes).

- **Loads.** Each load is watts times an on/off profile (steady, windows, a block, a duty cycle with a random phase, or
  random uses in windows), times a chance that it runs that day. Its current is `I = P / (V pf)` at the lagging angle
  `acos(pf)`, as a phasor.
- **The device.** It sends `min(P_rated, P_panel * sun(t) * haze * 0.932 / 0.96)` back at unity power factor; `sun(t)`
  is the heat model's clear-sky table (pvlib Ineichen and the PVWatts v8 chain, from plugs-models `gen_sun.py`); 0.932
  is the twin's weighted efficiency (GAPS 13), 0.96 the sun table's own inverter.
- **Currents.** Kirchhoff's current law on a radial line: what flows past a segment is the sum of what is injected at it
  and beyond. A shared-neutral branch has two legs and a neutral carrying their difference.
- **The breaker.** A thermal element: `h <- target + (h - target) e^(-1/tau)` with `target = (I / rating)^2`, opening
  when `h > 1.25^2`. tau is fit to UL 489's 100 % and 135 % points (plugs-models `heat.rk`).
- **Heat.** Each segment's conductors heat by a first-order balance: power in `R20 (1 + alpha (T - 20)) sum I^2`, out
  `(T - T_wall) / Rth`, time constant tau, stepped exactly over each minute. Rth and tau come from NBSIR 80-2129, NBS
  78-1477 and PI Berlin's tests, through `heat.rk`.
- **Voltage.** The outlet's voltage is the service less `R I` of each segment on the way, out and back (a shared neutral
  carries the difference), plus the rise a rooftop system puts on the service drop.
- **Gates.** Each counts only what the device changes: a wire over 90 degC that was not without it (`heat`), a conductor
  over its Code rating carrying more than without it (`adds`), a breaker that opens without the device and not with it
  (`hides`), an outlet pushed out of CSA's extreme range (`voltage`); and the design check that the gauge suits the
  breaker (`gauge`). A gate fails when more than 1 draw in 20 breaks it.
- **Cross-check.** The heat balance against plugs-models `heat.rk`'s port-check points and its loaded-to-the-breaker
  runs, and the stage 5 paper's split-receptacle arithmetic.

Guesses (?): the day's loads (heater, kettle, fridge, lights, washer, their times and shares), the segment lengths, the
haze, the wall air, the service voltage, the rooftop system.

### 7, the neighbourhood (`s07.rs`)

One 120 V leg of a split-phase 120/240 V secondary, as plugs-models `feeder.rk` sets it out. The far customer's voltage
is what the wire owner holds at the transformer, plus the rise through the transformer, along the secondary and on the
service drop, each `(P R + Q X) / V`. A 120 V unit sits on one leg (even odds); a rooftop system is hardwired at 240 V
and splits between the legs; the difference between the legs runs on the neutral. Two snapshots: a sunny low-load
midday and a winter evening. Limits: ANSI C84.1 Range A (114 to 126 V) and CSA's normal top, 125 V, at the service; the
transformer's nameplate. Gates for one unit in every home and for two; the hosting capacity; a comparison with
`feeder.rk`'s port-check point and its own runs.

Guesses (?): the held voltage, the transformer's size and X/R, the lengths, the customers, the loads, the rooftop share
and size.

### 8, the city (`s08.rs`)

A substation's homes as one load and one fleet, second by second over 30 minutes, after an outage ends. One unit's
return is a shape: wait, then a linear ramp to full or a step. The fleet's return is the convolution of the units'
start times with that shape, summed in time order. Seven fleets (A this device; B spread waits and a ramp; C identical
waits and a step; D a random delay and a step; E no wait; F a 50 s ramp; the rooftop systems), each with the greatest
one-second step and the time to 95 %. The load after a long outage is cold load pickup, `1 + (k - 1) e^(-t / tau)`.
The device's own wait (305.8 s) and ramp come from the twin's results.

Guesses (?): the homes, the adoption, the pickup and its fade, the rooftop share, the latency of a linked unit.

### 9, the province (`s09.rs`)

Each unit trips when the frequency or the voltage stays beyond a band for longer than a time, in stages. The bands are
each utility's (the Specification's `settings_by_utility`); the maker's tolerance spreads each unit's threshold,
`theta + N(0, sigma)`. Synthetic events (a dip to 59.3 Hz, a deeper dip, a fast rise, a voltage sag with a slow
recovery) are drawn as trapezoids; for each profile the stage counts the share of a fleet that trips. Essay 4's two
results are the reading: a fleet with one threshold trips all at once or not at all; a fleet spread over a band trips
no more than the share of the band crossed. The limit is the province's ride-through rule (Hydro-Québec's list, or
IEEE 1547 Category II).

Guesses (?): every event's depth and times, the sigma of the thresholds, the fleet's size, the light, Alberta's peak.

### 10, the country (`s10.rs`)

The design check of the materials file (every gram placed, every place given a stream), then the fleet: units sold a
year times the grams of each substance, retired a lifetime later, gives tonnes a year in each recycling stream and
kilograms of each critical mineral; a year's output per kW of panel in 20 cities (merit M3, PVWatts v8) times the units
in use, beside Statistics Canada's generation (table 25-10-0015-01).

Guesses (?): units sold, life, the share that reaches a recycler.

## Equal to the Python

The Python was retired on 21 December 2026, after the last comparison: both ran on the same tree (8605ba3) at seeds 7, 11
and 13, all ten stages, and gave the same 77 files each time, byte for byte, stamps and `predictions.sha256` included,
but two fields named and masked: the clock time (`at`) that begins each JSON line, and each stage's `seconds` in
`stages.json`. A quick run at seed 7 and `--only 2 6` at seed 11 were the same too, and so were the lines each printed but
their seconds. A stage's task for a model (`--prompt`, `--ask`) was compared with a stand-in for `claude` and no model
called: 65 files over 15 cases, the four prompts byte for byte, and each kept answer and printed line but the turn's
seconds and the minute it was asked (BENCH-IN-RATTLE.md).

Before that, the two were compared by a script outside the repository: every file of both runs is parsed and compared, strings,
booleans and nulls exactly, numbers within 1e-9 relative, with the clock time of each line left out; each side's
`predictions.sha256` must be the hash of its own `predictions.json`.

On 20 December 2026 all 40 files of a full run (seed 7) were equal **byte for byte** once each line's clock time was
taken out, and so were all 40 of a quick run at seed 11: the same predictions hash, the same verdicts, the same pool
scores, every number to the last bit. The Python took 3 min 15 s for stages 6 to 10 on the loaded machine, the Rattle
20 s.

To be equal to the bit, both languages do the same IEEE 754 operations in the same order:

- numpy's pairwise sum for row sums (8 accumulators, blocks of 128) in `arr::pairwise`;
- numpy's `interp`, `percentile` (linear), `rint` (ties to even) and the floor remainder;
- a current's phasor as `I pf - j I sqrt(1 - pf^2)` and its size as `sqrt(re^2 + im^2)`, in plain arithmetic in both
  languages. numpy's own `abs` of a complex array scales by the larger part and fuses a multiply-add
  (`L sqrt(fma(q, q, 1))`, q = S / L): it was the correctly rounded value only 67 % of the time, and it depends on the
  processor. `cos(acos(pf))` and `tan(acos(pf))` went the same way;
- correctly rounded `exp` and `ln` (`exp_nearest`, `ln_nearest`). numpy and Python call glibc's, which gave a
  different last bit on 14 of 20,000 points tried; no output of seed 7 or 11 met one. A run that does would differ in
  its last bit, inside the 1e-9;
- Python's `repr`, `:g`, `.Nf` and `round(x, n)` for floats, and `json.dumps`' escapes and separators, in `value.rs`;
- SHA-256 (FIPS 180-4) in `sha.rs`, for the stamp and the predictions' hash.

The stamp hashes the graders' files, `places/*.json` among them. Since 21 December 2026 the list is written once, in
`engine/engine.json` under `stamp.graders`, and the engine and `place/src/common.rs` read it there (and
`stages/common.py` did, until it was retired on 21 December 2026). Before that each kept its own copy, and they fell out of step twice. The Rattle list had first
fallen behind the Python's when the gates merged (0818bd7: 11 patterns against 16, 87 files against 96, so a different
stamp on every line); it was brought level on 20 December 2026, with `place/main/*` added to both. Stage 10 at seed 7
was then equal byte for byte again, stamps included, and so was its refusal when the pinned file's hash differs.

`tests.rs` holds golden values the Python printed (sums, interpolation, percentiles of `split`, formats, `dumps`,
SHA-256's own test vectors), so the tests need no Python.

## The Solver port: what a real simulator would send back

These stages solve their physics by hand, in closed forms, because they must run thousands of draws in seconds. Where
a real simulator is the better reference, the shapes below are what a station would send it and get back, per
`DATA-MODEL.md`'s Solver port: a design (the part it solves), solver settings, test conditions in; results in a file
out. The station keeps the verdict, so no limit goes to the simulator. The session "Whole-stack Rattle integration"
owns the ports of OpenDSS and EnergyPlus; nothing here ports them.

**A branch-circuit solver for stage 6** (a circuit solver such as the ngspice port, or OpenModelica's Modelica.Thermal
with Electrical.Analog):

```json
{"send": {
   "design": {"branch": {"breaker": [15, "A", "K", "..."], "awg": 14, "wiring": "shared neutral",
              "segments": [{"length": [6.1, "m", "?", "..."], "r20": [0.00828, "ohm/m", "K", "..."]}],
              "loads": [{"at": 2, "leg": 1, "watts": "profile id", "pf": [0.95, "", "?", "..."]}],
              "device": {"at": 1, "leg": 1, "watts": "profile id"}}},
   "settings": {"step": [60, "s"], "steps": 1440, "law_of_heat": "first-order, R(T) = R20 (1 + alpha (T - 20))",
                "breaker": "thermal, UL 489 fit"},
   "conditions": {"service_volts": [120, "V"], "wall_air": [20, "degC"], "rth": [1.2, "K m/W"], "tau": [600, "s"],
                  "profiles": {"profile id": [0.0, "...one value a minute..."]}}},
 "back": {"per_minute": {"segment_amps": "[segment][conductor][minute]", "conductor_temp": "[segment][minute]",
                         "outlet_volts": "[minute]"},
          "breaker_opened_at": "minute or null", "energy": {"loads_kwh": 0.0, "device_kwh": 0.0}}}
```

**A feeder solver for stage 7** (OpenDSS's port): a three-wire secondary with its transformer, drops and loads, solved
as a power flow at each snapshot, unbalanced, with the neutral.

```json
{"send": {
   "design": {"transformer": {"kva": [50, "kVA", "?"], "pct_z": [2.0, "%", "E"], "x_r": [2.0, "", "?"]},
              "secondary": {"length": [60, "m", "?"], "r": "...", "x": "...", "neutral_ratio": "..."},
              "homes": [{"drop": {"length": "...", "r": "...", "x": "..."}, "leg": "a", "units": 1, "rooftop_kw": 0.0}]},
   "settings": {"solution": "snapshot power flow", "tolerance": [1e-6, "pu"], "max_iterations": 50},
   "conditions": {"held_volts": [122, "V"], "snapshots": [{"name": "midday", "sun": 1.0, "load_kw": "..."},
                                                         {"name": "evening", "sun": 0.0, "load_kw": "..."}]}},
 "back": {"per_snapshot": {"service_volts": "[home][leg]", "neutral_amps": "[span]",
                           "transformer": {"kva": 0.0, "reverse": false}}}}
```

**A building model for stage 6's day of loads** (EnergyPlus's port): in place of the guessed load profiles, the
schedule of each circuit's watts for a Calgary bungalow on a design day, and the wall cavity's air temperature where
the cable runs. It would take the building (envelope, heating, appliances), a weather file and a design day, and return
watts a minute for each circuit and the cavity's temperature.

Stages 8 to 10 need no simulator: their models are counts and convolutions. Stage 9 would gain from a grid's recorded
events (a system operator's frequency and voltage), which is data, not a solver.

## Not done yet

1. **A golden run in the repository.** With the Python retired, nothing compares a run's files with an earlier one but
   a person reading the diff of `results/stages/`. A golden copy of one quick run's files, held under `place/golden/`
   and checked by a test with the stamp, the clock times and the seconds masked, would catch a change no one meant.
2. **Contracts.** The crate is in Rattle's Rust dialect, proved safe by the build but with no functional contracts.
   The first to add: `split` returns values inside its cuts; `pairwise` equals the sum of its terms within
   `n * eps * sum |x|`; `quantile` lies between the samples around it; a gate's share is in [0, 1]; the solved branch
   meets Kirchhoff's current law at every node (the seg sums).
3. **The house's loads** are guesses. A building simulator (above) or a metered house would replace them; until then
   the heater, kettle, fridge and lights are marked ?.
4. **The street** is a closed form of `feeder.rk`. A power flow with the neutral, from the OpenDSS port, would test it
   at the snapshots; IEEE's European LV test feeder or a Canadian wire owner's secondary would be the case to use.
5. **The island case** of stage 7 (many units when the primary opens) needs the twin's rig with many inverters on one
   bus (GAPS 12); it is written up and not run.
6. **Stage 9's events** are synthetic. Recorded events from AESO, BC Hydro, Hydro-Québec or IESO would replace them.
7. **Stage 10's records**: no national record of e-waste by stream or of minerals in it was found; Canada's e-waste
   figure is secondary and partial.
