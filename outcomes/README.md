# outcomes: what each check is for

The Bench should say what a device has to achieve, and leave the way there to whoever designs it. This folder holds one row for each thing that the Bench checks, scores, gates or tells an agent, and says whether it is an outcome or a habit.

## The rule for a new score

**A new check, score, limit, weight or instruction names the outcome it serves before it counts.** Add its row to `audit.json` in the same commit:

1. `outcomes`: which of the fifteen in `outcomes.json` it serves. An outcome is something that a person, a home or the grid would notice.
2. `label`: `outcome`, `stand-in`, `law or safety rule`, `human habit` or `no opinion`.
3. For a stand-in or a habit, `direct` and `by`: is the outcome itself measured already, and by which row? If it is, score the outcome and show the stand-in.
4. `verdict` and `why`, in a sentence that a stranger can check.

Two things are refused whatever the reason given: a human habit that is kept as a gate or a weight, and a safety rule that is loosened here. A safety rule that looks like habit says so in `david`, and stays as it is until he decides.

```sh
B="bazel run --disk_cache=$HOME/.cache/kirchhoff-disk-cache"
$B //outcomes:check                 # exit status 1 if a live check has no row, or a row is wrong
$B //outcomes:check -- --open       # what is left for David
bazel test //outcomes/...           # the same, and the checker's own tests
```

The check reads the ids from the live files that `surfaces.json` names. So a station added to `bench/stations.json`, a weight in `bench/weights.json`, a numbered rule in `gates/src/small.rs` or a tool in `drawing/src/tools.rs` fails until it has a row. A row about a sentence quotes it, and fails when the sentence changes. A figure that is only shown, such as part count, fails if it is given a weight.

It can't see a new sentence in a prompt, or a new term inside a formula. Those need a person to add a row.

## The files

| File | What it holds |
| --- | --- |
| `outcomes.json` | the fifteen outcomes, who notices each, and its rows in the specification |
| `audit.json` | the rows |
| `surfaces.json` | which live files hold the ids |
| `VERSION-2.md` | what the audit changed in the Bench on 22 December 2026, and what moved |
| `designs/` | the designs that test the audit, and what each version of the Bench says of them |
| `results/` | whether a measure of size or tangle goes with a hand-in's failed stations: ten hand-ins, too few to say |
| `core/`, `src/` | the checker |

The audit's first five changes are live since Bench version 2 ([`VERSION-2.md`](VERSION-2.md)). The rest of its verdicts are proposals. The scoring reads nothing in this folder.

The same program can hold another bench's rows to the same outcomes:

```sh
$B //outcomes:check -- --root OTHER --folder FOLDER --outcomes "$PWD/outcomes/outcomes.json"
```

Neutral measures that an agent may ask for, and that are never scored, are in [`measures/`](../measures/README.md).

## Requirements with no outcome

An outcome names its rows in the specification (`requirements/micro-inverter.json`), and the check fails if a name isn't there. The other way round there is a gap: 17 of the ids there join to no outcome (security, links and radio, disclosure, and going on when the maker closes). Nothing in the Bench scores them today, so the audit has no row for them either.

## The clause register

A register of the Specification's clauses is being built on the branch `spec-clauses` (`clauses/register.json`). The two join in two ways. An outcome's H and C rows are clause ids there. And the register names the station that tests each clause, so a clause leads to a station, to that station's row here, and to its outcomes. Read on 22 December 2026, all 17 stations that it names have a row, once `trip` and `jump` under a utility's settings (`trip-bc-hydro` and seven more) are read as `trip` and `jump`.
