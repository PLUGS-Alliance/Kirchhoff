# runlog

The append-only log of a long run, in Rattle. It took the place of `runs/log.py`, which was retired on 21 December
2026 (`BENCH-IN-RATTLE.md`). One line when a part starts and one when it ends, each
with the clock, the commit, and the tokens used by then, read from Claude Code's transcripts. Each line carries the
link of the line before it, so an edit is found.

    runlog LOG start PART [--note TEXT] [--at TIME]
    runlog LOG finish PART --verdict TEXT [--note TEXT] [--agents ID ...] [--outside FILE.json ...]
    runlog LOG note PART --note TEXT
    runlog LOG check
    runlog LOG table

From the repository's root:

    bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //runlog
    bazel-bin/runlog/runlog runs/2026-12-20-bench.jsonl start PART [--note TEXT]

or `bazel run --disk_cache=$HOME/.cache/kirchhoff-disk-cache //runlog -- runs/2026-12-20-bench.jsonl start PART`. Under
`bazel run`, the log's path is read from the folder the command was started in. The built program is quicker, and it
does not wait for a Bazel build that is running. It finds the root by `KIRCHHOFF_ROOT`, by the Bazel workspace, or as
the folder at or above the working folder that holds `runlog/BUILD.bazel`, and it starts `git` in `ROOT/runs`.
`RUN_TRANSCRIPT` names the session's transcript.

The command line, the lines it writes and what it prints were Python's `log.py`'s, byte for byte, but for the program's
name.

## Parts

| Crate | What it holds | Proof |
|---|---|---|
| `//runlog/core` | the chain, `check`, a new line, token sums and dollars, `table`. Pure: no file, clock, process | memory-safe, and the chain's contracts below |
| `//runlog` | the adapter and front door: the command line, the log file, the clock, the transcripts, `git` through //run | none: //run calls the C library |

The prices are a file, `core/src/prices.json`, with their source (the Claude pricing page, read 2026-12-20). The core
reads it when it is built.

## Method

- **A line's link** is the first 16 hex digits of its SHA-256 (FIPS 180-4, the `sha256` crate); the first line
  carries the empty text's, `e3b0c44298fc1c14`.
- **The chain** (`core/src/chain.rt`, proved):
  - `follows(afters, links, first, i)`: true only if line i carries the link it must, and false only if it does not.
  - `holds(afters, links, first)`: true only if every line follows the line before it (`specs.Chained`).
  - `kept(lines, committed)`: true only if the log begins with every committed line, unchanged.

  `check` names each line that `follows` refuses, and says "none changed" only if `holds` and `kept` say true.
- **Tokens** (`core/src/tokens.rs`): one message can have several lines in a transcript, and the last counts; a model
  named `<...>` is left out; the 1-hour cache writes are taken out of all cache writes. Dollars are the tokens at the
  list price, rounded to cents, or `null` if a model has no price.
- **The table** (`core/src/table.rs`): Python's arithmetic, step by step (exact `int` sums, a `float` share), so the
  rounding is the same.

## Equal to Python

On 21 December 2026, before `log.py` was retired, both ran on copies of the three logs in two scratch git repos with the
same commit, with frozen copies of the session's transcript and its 38 agents', under `TZ=America/Chicago`: `check`
and `table` of each log, two `start`s (one late, with `--at`), a `note`, two `finish`es (one with `--verdict`, `--note`
and `--agents` of two agents), and three wrong command lines. Each printed the same, with the same exit status, and the
logs they wrote were the same, line for line, but for the clock (`at`, `written`) and so the link (`after`). Each side's
`check` passed on the other's log. Python 3.13's `argparse` writes a wrong choice as `choose from start, finish`; this
writes Python 3.11's `'start', 'finish'`. `bazel run //runlog` from the root appended to the log named by a relative
path.

Before that, checked by a script kept outside the repository, on copies of the three logs of 2026-12-20 in two scratch git repos
(one for each language), with frozen copies of a finished session's transcripts. 61 comparisons, all equal:

- `check` and `table` on each live log; on an edited line, a line taken out, a line changed after its commit, a line
  whose `after` is a number, an empty log and a missing one: the same output and exit status.
- 14 command lines, wrong and right, and `-h`: the same text, but for the program's name.
- 8 new lines from the same base (start, late start with `--at`, finish with `--agents`, with `--outside`, a note, a
  finish with no verdict, `--at ''`), with and without transcripts: the same line, but for the clock, the same printout.
- Each side's `check` passes on the other side's extended log.
- Transcripts with hidden files, folders in folders, an agent named `session` (which takes the session's place, as in
  Python), a line that is not UTF-8, and a line that is a JSON list (which stops both).
- The clock under 12 values of `TZ` (Lord Howe, Kathmandu, Chatham, Dublin, POSIX rules, none): the same offset.

`bazel test //runlog/core:runlog_core_test` holds Python's answers for the link, `check`, a new line, token sums and a
table of a log made for the test (four parts, an agent's part, `--outside` figures, a model with no price, a finish
written in another zone).

## Tactical calls

- **Prices in a file, built in.** Files hold facts; the binary needs no file at run time to price tokens.
- **The repository's root** stands in for the folder of `log.py`, since a binary has no such folder. It is found by
  `runlog/BUILD.bazel` since `log.py` went.
- **Under `bazel run`, the program starts in the folder it was called from** (`BUILD_WORKING_DIRECTORY`), so a log's
  path reads as the caller meant it.
- **Where Python stops with a traceback** (a line that is not JSON, a time that can't be read), this writes
  the exception's kind and message (`runlog: KeyError: 'after'`) to standard error and exits with 1, as Python does.
  Standard output is the same.
- **A transcript is read once** and summed twice (all together, and each alone); Python reads it twice.

## Not done yet

- A `part` that is a number, or an agent that is not a text, is keyed as Python keys it for `int`, `float` and `bool`;
  a NaN part is not.
- A transcript path with `*`, `?` or `[` in it: Python's `glob` reads them as patterns; this reads them as names.
- A transcript or a log that is not UTF-8: Python replaces bad bytes in transcripts (so does this) and stops on a bad
  log (so does this, with another message).
- The help text is written for 80 columns.
- A contract for the token sums (each model's sum is the sum of its last lines) would be the next proof.
