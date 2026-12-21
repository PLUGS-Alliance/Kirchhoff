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
