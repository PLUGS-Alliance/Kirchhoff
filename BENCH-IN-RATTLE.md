# Moving the Bench's Python to Rattle: a plan

David asked on 20 December 2026: why is any of this in Python, when Kirchhoff is written in Rattle? This file answers that and plans the move. Nothing here has been ported yet.

## Why it is in Python

Kirchhoff says of itself: "The checks are in Rattle." The Bench broke that rule, and nobody decided to break it. The Bench was built in one day, 20 December, to grade the designs that models hand in. Three things pushed it into Python:

1. **Rattle can't start a process.** Its guide says so under "What is missing". The Bench has to run ngspice, which runs inside KiCad's Docker image. It also has to ask a model for a design, which it does through the `claude` command. Neither can start from Rattle. The twin has the same limit, so it writes a deck, a Python script runs ngspice, and the twin judges the answer.
2. **The twin's rooms knew only the reference.** Its circuit, chip and firmware rooms find parts by the reference's designators, such as `Q7` and `K1`. A model's design has its own names. To grade any design of the family, the Bench wrote its own decks and judges in Python. It did not teach the twin to find parts by kind and net.
3. **Speed.** A Rattle build verifies the whole crate after every edit. Python, numpy and its FFT let one day's work produce a running grader.

Tonight's helpers then wrote the ten stages in Python, following the Bench's pattern.

One correction to an earlier note: the twin is not plain Rust. Its `.rs` files are Rattle's Rust dialect, built by Rattle's compiler (`rattle_binary`). Rattle checks them for memory safety but proves nothing about what they compute. Only `board/`, `circuit/`, `units/` and `control/` are proved against a specification.

## What proving the grader would give, and what it can't

A proof would show, for every design and not only the ones tried:

- The score is exactly the written formula of the figures, so a failed gate scores 0 and a better figure never lowers the score.
- Every limit that a grader uses comes from the pinned specification. None is defaulted or typed into the code.
- The builder adds to a hand-in only the given control board, and refuses a hand-in that breaks a stated rule.
- Each verdict follows from its figure and its limit.

A proof can't show that the physics is right. Whether ngspice's models, the heat model or a stage's world matches a real unit is a question for the lab, for stages 4 and 5, and for the loop review. As Kirchhoff's README warns, a wrong specification still proves.

## Each Python piece, and where it goes

Lines are Python lines on `whole-bench` tonight.

| Piece | Lines | What it does | Goes to | What a proof gives |
| --- | --- | --- | --- | --- |
| `bench/spec.py` | 290 | loads the pinned class and the limits file, composes a design with a profile | **Rattle, proved**: a `spec` crate that the twin reads | every limit comes from the pinned file; a missing key is refused; amounts are exact |
| `bench/score.py` (the formula) | ~120 of 288 | completeness × the weighted geometric mean of five figures | **Rattle, proved** | the score is the formula; a gate fails to 0; it rises with each figure |
| `bench/complete.py` | 142 | the gates: what a working device must have | **Rattle, proved**, beside `circuit/` | each gate is a written property of the circuit's graph |
| `bench/small.py` | 448 | the control board's rules: pins, supplies, senses | **Rattle, proved** | the board's rules hold for any hand-in |
| `bench/family.py` + `family.json` | 441 | builds a hand-in into a device file | **Rattle, proved** | the builder adds only the given board |
| `bench/deck.py`, `judge.py`, `rooms.py`, `solve.py` | 1,146 | writes ngspice decks for any design, judges the answers, FFT | **the twin's circuit room**, taught to find parts by kind and net; Rattle, unproved at first | one circuit room instead of two. The verdict layer can be proved once the figures are read |
| `bench/classspec.py`, `scorecard.py` | 351 | scores against the class's rows, writes the scorecard | the scoring part: **Rattle, proved**. The writing stays as glue | the class score is a formula of the rows |
| stages 1 to 10 (`stages/s*.py`, `common.py`, `place.py`, `bench_device.py`) | 4,286 | each stage's world, its pool and its judge | the **judges and the stamp** go to Rattle, unproved first. The **world generators** stay outside: they write a pool file that is hashed and stamped | a stage's verdict follows from the pool. Whether the world is right remains a matter of sources and marks |
| `bench/grade.py`, `bench/mcp.py` | 236 | one call that grades, over MCP | **tools on Kirchhoff's MCP server** (`server/`, already Rattle), plus a small outside runner | one engine. The runner only moves files |
| `bench/ask.py` | 125 | gets a design from a model through `claude -p` | **stays outside** | none needed: it judges nothing |
| `tests/spice.py`, the ngspice runner in `solve.py` | ~80 | runs ngspice in Docker | **stays outside** until a Rattle solver replaces ngspice, if ever | none |
| `runs/log.py`, `review/check.py` | 299 | the time and token log, the loop-review gates | **stays outside** | bookkeeping, not grading |
| `bench/faults/`, `bench/test.py`, `tests/*.py` | ~2,600 | plants faults, tests | **stay as test drivers**. New Rattle code gets `#[test]` functions | |
| `viewer/`, `papers/`, `materials/`, `firmware/build.py`, `stations_table.py`, `keep.py`, `compare.py` | ~3,200 | pictures, papers, build scripts, tables | **stay outside** | they show results and grade nothing |

About 5,000 lines would move, about 1,500 of them into proved crates. About 8,900 stay outside as glue, tests and presentation, and none of those lines may decide a score.

## What Rattle can't do yet, and what that costs

| Gap | Where it bites | Way round |
| --- | --- | --- |
| No process start | ngspice in Docker; the model's turn | a runner outside moves files: the twin writes decks, the runner solves them, the twin judges. The twin works this way already |
| No TLS | asking a model over HTTPS | stays outside, in `ask.py` |
| Float arithmetic must be proved free of NaN | the score's geometric mean, the judges | prove the score in exact units where it can be, as `units/` does. Elsewhere use `MaybeNan` and prove only the decision layer |
| Few library contracts, for example on what iterators yield | proofs over lists of parts and nets | write loops with indices, as `circuit/` does |
| No FFT, no numpy | distortion and noise | write an FFT in Rattle's Rust dialect, unproved. The ray tracer and zlib show numeric code is feasible |
| Very large functions can exceed AnTT's step limit | the builder, the decks | keep functions small |
| Every build verifies the whole crate | slow edits | the guide's faster loops; port pieces that have stopped changing |

## Order

| Step | What | Rough size |
| --- | --- | --- |
| 0 | Every stamp states which graders are proved. Today none are | an hour |
| 1 | A `spec` crate: the pin, the limits file and profiles, read by the twin instead of `rules` in the device file | 1 session |
| 2 | The score and the gates (`score` formula, `complete`, `small`), proved | 1 to 2 sessions |
| 3 | The builder (`family`), proved | 1 to 2 sessions |
| 4 | One circuit room for any design: the twin finds parts by kind and net, takes over `deck`, `judge` and `rooms`, and gets an FFT. This also clears the separation audit's main Rattle item | 3 to 4 sessions |
| 5 | The stages' judges and the stamp in Rattle; the world generators write hashed pools | 4 to 6 sessions |
| 6 | `grade` and the MCP tools on `server/`, with the small runner outside | 1 to 2 sessions |

That is about 11 to 17 sessions. Steps 1 to 3 give the most per line, because they cover the number that ranks designs. Step 4 removes the second circuit room that should not exist.

Replacing ngspice with a solver written in Rattle is not in this plan. It would be the largest single piece, and ngspice's models are tested by many people. My recommendation is to keep it outside.

## Tonight's separation fixes: Python now, port later

They land in Python tonight, for four reasons:

1. The separation lives in the data and in the call, not in the language. The pinned class, the limits file, the four profiles, `family.json` and `grade(design, spec, profile) → stamped score` carry over to Rattle unchanged. A port reads the same files.
2. The fixes on the twin's side go straight into Rattle, because the twin is Rattle: the touch voltage read from the specification, parts found by role, and stable finding ids.
3. A proved port needs its specification written first: what the score means, what a gate promises. That is design work, not translation, and translating at night would give unproved code with Rattle's slower edits.
4. Two helpers are changing the twin tonight. A port now would collide with them.
