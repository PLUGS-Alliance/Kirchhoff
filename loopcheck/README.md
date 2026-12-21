# loopcheck

The loop review's two gates and its measures, in Rattle. It took the place of `review/check.py`, which was retired on
21 December 2026 (`BENCH-IN-RATTLE.md`), with the same output and exit status.

    bazel run --disk_cache=$HOME/.cache/kirchhoff-disk-cache //loopcheck    # prints the measures; exit status 1 if a gate fails

- **Gate 1, the stamp.** Every score the Bench keeps names the Specification revision it was graded against and the
  four other things it rests on: the stamp has `specification`, `tests`, `bench`, `pool`, `weights` and `id`, each
  with a value that Python takes as true (as `stages/common.py`'s `stamped` read it, until 21 December 2026; the fields are engine/engine.json's `stamp.keys`). The gate is 100 %.
- **Gate 2, a fate for each finding** in `review/findings.json`: changed with a version, parked with a reason and a
  date to look again, or dropped with a reason. After a review date has passed, a finding found before it with no
  decided fate fails the gate.
- **The measures** are diagnostics: waiting findings and their median age, proposed fates, closed against opened,
  regressions.

The scores are found as `check.py` finds them: `results/bench/*.json`, `results/micro-inverter/scorecard.json`,
`results/stages/stages.json`, `results/stages/*/summary.json`, and the rows of `results/stages/*/*.jsonl` whose `kind`
is `score`. Run it in Kirchhoff's repository, under `bazel run //loopcheck`, or with `KIRCHHOFF_ROOT` set.

## Parts

| Crate | What it holds | Proof |
|---|---|---|
| `//loopcheck/core` | the gates, the measures and the text. Pure: given the scores, the findings and the day | memory-safe, and gate 1's contract below |
| `//loopcheck` | the adapter: finds and reads the files, takes the day from the local clock (//clock) | memory-safe: it starts no program |

## Method

- **Gate 1** (`core/src/stamp.rt`, proved): `full(names, truthy, keys)` says true only if, for every key, the stamp
  has a field of that name whose value is true (`specs.Full`, `specs.Has`). The adapter hands it the stamp's field
  names and whether each value is true to Python.
- **Dates** are read as Python 3.11's `date.fromisoformat` reads them (//clock), so `2027-W02-1` and `20261219` pass
  and `2027-13-01` does not.
- **The median** is `statistics.median`: the middle age, or the mean of the middle two as a `float` (`1.0`, `2.5`).

## Equal to Python

- On 21 December 2026, before `check.py` was retired: both on the repository as it was (57 scores, 47 findings), from
  the root and from a folder below it: the same standard output and error, byte for byte, and exit status 0.

- `core/src/golden.rs`: Python 3.11.3's own answers for `main()` on 9 made-up cases, with the day fixed: decided,
  waiting and late findings; more than ten scores without a full stamp; revisions with an empty text and a non-ASCII
  one; an even and an odd number of ages; and five ways to stop (a null look-again date, an id that is not a text,
  no findings file, findings that are not JSON, a null `on`). The output before the stop is the same.
- A script kept outside the repository compares the two programs on the repository as it is and on 7 changed copies
  of it (stamps taken out, hidden files, folders `a` and `a-b`, a held review, a bad date, an empty line in a log, no
  findings file, no results): 8 of 8 the same, with the same exit status.
- A wrong `has` (true when the key is missing) and a wrong link in //runlog's chain were both refused by the prover.

## Tactical calls

- **Where Python stops with a traceback** this prints what Python printed before it, then `loopcheck: KIND: message`
  on standard error, and exits with 1.
- **The root** is found from `KIRCHHOFF_ROOT`, the Bazel workspace, or `review/findings.json` above the working folder,
  since a binary has no folder of its own as `check.py` had.

## Not done yet

- A revision that is a number is sorted as Python sorts numbers; a mix of numbers and texts stops, as in Python, but
  with another message.
- A file that is not UTF-8 stops both, with another message.
- Gate 2 has no contract yet. The next would be: the gate fails if any finding's fate or proposal is not well formed.
