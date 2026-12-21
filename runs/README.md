# runs: the logs of long runs

Write to a log from the repository's root with `//runlog`, the Rattle program that took the place of `runs/log.py` on
21 December 2026:

    bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //runlog
    bazel-bin/runlog/runlog runs/2026-12-20-bench.jsonl start PART [--note TEXT] [--at TIME]
    bazel-bin/runlog/runlog runs/2026-12-20-bench.jsonl note PART --note TEXT
    bazel-bin/runlog/runlog runs/2026-12-20-bench.jsonl finish PART --verdict TEXT [--note TEXT] [--agents ID ...] [--outside FILE.json ...]
    bazel-bin/runlog/runlog runs/2026-12-20-bench.jsonl check
    bazel-bin/runlog/runlog runs/2026-12-20-bench.jsonl table

Each takes what `python3 runs/log.py` took, and writes and prints the same. `bazel run
--disk_cache=$HOME/.cache/kirchhoff-disk-cache //runlog -- runs/2026-12-20-bench.jsonl ...` does the same, but it waits
for a Bazel build that is running. `RUN_TRANSCRIPT` names the session's transcript, as before. See `runlog/README.md`.

A line is never changed. Each one carries the link of the line before it, so `check` finds an edit, and it compares the
log with the one in the last commit.

## A run's folder

`runs/2026-12-21-reference/` is the first: a run of the whole micro-inverter under four profiles, made from the results
kept on 21 December. `request.json` says who asked and which files it reads; `traces/` keeps the island traces it made;
`result.json` and `result.html` are what `//runview` makes of them. See `runview/README.md`.
