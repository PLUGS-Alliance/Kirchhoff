# keep

Keeps a scored design in the repository, small (the hand-in, the score's figures, and each
station's verdict with what broke and the three findings nearest their limits), and prints the table of what was kept.

    keep OUT NAME HAND_IN SCORE [--round N] [--usd X] [--model M]
    keep OUT --table

It took the place of `bench/keep.py` on 21 December 2026: the same command line, the same file written
(`OUT/NAME.json`, JSON with `indent=1`), the same table, the same exit status. A kept
text with `/home/` or `/tmp/` in it is refused, with Python's message, and nothing is written.

## Parts

| Crate | What it holds | Proof |
|---|---|---|
| `//keep/core` | what is kept, its text, a row of the table. Pure | memory-safe |
| `//keep` | the adapter: the command line, reading the hand-in and the score, writing the kept file, reading the folder | memory-safe: it starts no program |

## Method

- **Nearest findings:** those that hold and have a limit that is not zero, sorted by `|limit − value| / |limit|`, ties
  kept in their order (a stable sort, as Python's `sorted`), the first three.
- **The text** is `json.dumps(kept, indent=1)` (//pyjson), with Python's order of fields: `--model`, `--round` and
  `--usd` first, then the score's figures in `keep.py`'s order, then `stations` and `design`.
- **The table** formats with Python's `.2f` and `.0%` (//pyjson), files sorted by name.

## Equal to Python

- `core/src/golden.rs`: Python 3.11.3's `keep()` on scores rebuilt from three kept designs in `results/bench/`, with
  findings added to test the order (no limit, a zero limit, ties, an `int` limit), and its table of the three.
- A script kept outside the repository runs both programs, Python under the same name: the table of
  `results/bench/` as it is; keeping three designs with all options, with none, with `--round ' 0_7 '` and
  `--usd 1e3`; a refused path; a missing hand-in; 8 wrong or odd command lines and `-h`. 23 of 23 the same: printout,
  exit status and the file written.
- On 21 December 2026, before keep.py went: the table of `results/bench/` (12 lines), and two designs kept from fresh
  scores (the reference with `--round 1 --usd 0.5 --model m`, and a hand-in that can't be built, with no options):
  the same printout, exit status and file, byte for byte.

## Tactical calls

- **Where Python stops with a traceback** this writes `keep: KIND: message` to standard error and exits with 1.

## Not done yet

- A finding whose nearness is NaN is sorted as if equal to its neighbours; Python's order there is not defined.
- The help text is written for 80 columns.
