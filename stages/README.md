# The Bench's ten stages

Each stage of the Bench runs here in its digital form, scored and logged. The ten stages are those of the stages paper of 18 December 2026: 1 Design, 2 Supply chain and logistics, 3 Assembly, 4 Test, 5 Disassembly and recycling prep, 6 House, 7 Neighbourhood, 8 City, 9 Province, 10 Country.

```
python3 stages/run.py            # all ten, about 20 minutes
python3 stages/run.py --quick    # the short forms, for a check
python3 stages/run.py --only 1 6 # some of them
```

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
| 1 Design | digital: running | [`s01_design.py`](s01_design.py): the 21 stations on the reference design, the predictions, the Bench's scored designs, the planted faults | the newest fault set's detection score |

### 1 Design

Stage 1 is what the Bench already did, in the stages' form. It runs no new simulation: it reads the twin's last full run in `results/micro-inverter/`, the scored designs in `results/bench/` and the planted fault sets.

- **Stations.** All 21 stations and checks on the reference design, each a measure and a verdict.
- **Predictions.** Eight figures of the reference design, each as a p5, p50 and p95, hashed before stage 4 measures anything: weighted efficiency, distortion, the time to let go after a jump, the voltage on the blades, the longest island, conducted noise, the hottest part's headroom and the share of false trips. Stage 4 checks them against what the unit does.
- **Designs.** Each design the Bench scored, with its score against the reference and its index against the best design so far ([`bench/classspec.py`](../bench/classspec.py)).
- **Pool.** The three fault sets that another model planted and a third judged blind. The stage's score is the newest set's detection score: 1 − missed/faulty − refused/sound.

The physical form is Rev 1: the worst, the median and the best scored designs built as real units, and measured in stage 4.

## The stages in place, 6 to 10

Stages 6 to 10 put the device where it lives, from one house to the country. Each runs end to end as a first, Rev 0
digital form: `python3 stages/run.py --only 6 7 8 9 10` takes about 30 s, and `--quick` about 15 s.

What they share sits in `stages/place.py`. Every input is a row with a mark (K known from a source that was read, E
worked out or read second-hand, ? a guess) and its source. A range `lo .. mid .. hi` is read as the 10th, 50th and 90th
percentiles, as PLUGS's Reckon models read theirs. Each prediction gives its 5th, 50th and 95th percentiles over the
draws, and is registered before any verdict is written. A limit comes from whoever is harmed: a code, a utility's rule,
a conductor's rating. It never comes from the device's own figure. No figure here is measured: each is a twin result.

Each stage has a pool in `stages/pool/NN-name.json`: faulty cases and sound cases, labelled from what was planted and a
hand sum, never from the stage's code. The score is `common.detection`: 1, less the share of faulty cases passed, less
the share of sound cases refused. A gate refuses a case when more than 1 day in 20 breaks it. Grades are diagnostics,
not targets.

A design check reads files only. The check is the stages paper's: predict now, measure the physical half later, score
the gap. Up the ladder most checks are design checks or the check; each stage says which.

## Stage 6, the house

**What runs.** A 1960s Calgary bungalow on a 100 A service, the stage 5 paper's first slice: seven branches of 14 and
12 AWG copper on 15 A and 20 A breakers, with lengths, a day of loads (fridge, lights, kettle, microwave, heaters at a
35 % chance, a hair dryer, a washer) and the device on the outdoor receptacle, which shares its branch with the dining
room. Minute by minute over a clear 1 March: the current in each conductor, a shared neutral where a receptacle is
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
