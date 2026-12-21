# ask

The Bench's loop with a model, in Rattle. It took the place of `bench/ask.py` on 21 December 2026. It asks a model for a design, in a fresh conversation with no tools, scores what comes back,
and with more rounds tells the model its verdicts and lets it hand in again.

    ask MODEL OUT --reference REFERENCE/score.json [--rounds 1] [--effort LEVEL] [--begin HAND_IN SCORE]
        [--workers 5] [--twin PATH]

Same command line, same files (`OUT/prompt.md`, `OUT/round-K/answer.json`, `hand-in.json`, `OUT/rounds.json`), same
printout, same arguments, folder and standard input for the model's program.

## Settings

| Variable | What it names | If it is not set |
|---|---|---|
| `BENCH_CLAUDE` | the model's program | `claude`, found on `PATH` |
| `BENCH_SCORE` | the scorer, run as `BENCH_SCORE HAND-IN OUT --reference R --twin T --workers N`; it writes `OUT/score.json` | `ROOT/bazel-bin/engine/score`, the engine's score: build it first with `bazel build //engine:score` |

`ask.py` scored in its own process (`score.score`); this starts the scorer as a program and reads back the
`score.json` it writes. The default was `python3 ROOT/bench/score.py` until 21 December 2026, when `//engine:score`
took its place; the command line and `score.json` are the same, so nothing else here changed.

## Parts

| Crate | What it holds | Proof |
|---|---|---|
| `//ask/core` | the catalogue as the designer sees it, the brief, the command of one turn, the object in an answer, what is told back, the line printed and the row of each round. Pure | memory-safe |
| `//ask` | the adapter: the command line, the files, the model's program and the scorer through //run | none: //run calls the C library |

## Method

- **One turn:** `claude -p --model M --output-format json --tools '' --setting-sources '' --strict-mcp-config
  --system-prompt '...'`, with `--effort` and `--resume SESSION` when given, the prompt on standard input, started in
  `OUT/desk`. The answer is what it prints, read as JSON; if that is not JSON, `M gave no answer: ...` with the first
  500 characters of its error output, and exit status 1.
- **The design** is the text from the first `{` to the last `}` of the answer's `result`, as Python slices it; if that
  is not JSON, a stand-in `{"name": "no JSON", "parts": null, "fault": ...}` with Python's message.
- **The next prompt** tells the scores, the missing functions, each station's verdict and up to 12 findings that fail,
  with Python's `g` and `.0%` formats (//pyjson).

## Equal to Python, with no model called

- `core/src/golden.rs`: Python 3.11.3's own answers: the catalogue table of `bench/catalogue/parts.json` (70 parts,
  byte for byte), the brief (its SHA-256), the object in 12 answers, what is told back of 5 scores (built, not built,
  a station with 20 findings), and the line and row of 4 rounds.
- A script kept outside the repository runs both programs in a copy of the repository, with a stand-in for `claude`
  that logs what it is given and prints fixed answers (no model, no cost): three rounds with a stand-in scorer; a run
  begun from a first answer; two rounds with the Bench's own scorer; a model that gives no answer; no rounds; 9
  command lines. 26 of 26 the same: printout, exit status, every file written, and the arguments, folder and prompt
  the model's program was given. `BENCH_CLAUDE` was checked with the stand-in by its path and no `claude` on `PATH`.

## Tactical calls

- **The program and the scorer are settings by environment variable**, so the command line stays `ask.py`'s.
- **No timeout.** `ask.py` gives a turn 3,600 s; //run has no timeout yet, so a turn that hangs hangs this.
- **`BENCH_DESK` is not passed on.** `ask.py` sets it in its own environment; //run can't set a variable, and neither
  `claude` nor the scorer reads it. The turn is still started at the desk.
- **Where Python stops with a traceback** this writes `ask: KIND: message` to standard error and exits with 1.

## Not done yet

- Not run against a design that builds: that needs the twin (`bazel-bin/twin/twin`), which this worktree has not
  built. The scorer is the same program either way, so only its run time would differ.
- What the model prints is read as UTF-8 with bad bytes replaced; Python would stop.
- The help text is written for 80 columns.
