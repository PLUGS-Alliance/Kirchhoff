# The drawing server's tests in Rattle

`tests/refusals.py` and `tests/score.py`, as Rattle tests. Every try they make, the Rattle tests make, from the same
data files, with the same expected refusals and the same scores. The Python stays.

| Target | What it runs | Time |
|---|---|---|
| `//server_tests:tries_test` | 9 `#[test]` functions, in process, against the server's own dispatch to `drawing::api`: 154 of refusals.py's 162 checks, and score.py's four sets of 2,878 boards, each set rebuilt with the same sha256 as score.py's | 0.7 s |
| `//server_tests:pipe_test` | the built `//server:server` over its MCP pipe, as `tests/client.py` speaks to it: all 162 of refusals.py's checks, with the same requests byte for byte, and 20 of score.py's boards, each with the verdict it gets in process | 1.2 s |
| `//server_tests:server_tests` | the library, with two proved modules (below) | 7 s to build and prove, from the disk cache |

refusals.py takes 2.5 s and score.py 1 min 57 s on the same machine, since each of score.py's boards starts a server.

```sh
BAZEL=bazel
FLAGS="--disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
$BAZEL test $FLAGS //server_tests:tries_test //server_tests:pipe_test
# The Python, which reads the same files:
$BAZEL build $FLAGS //server:server
python3 tests/refusals.py bazel-bin/server/server
python3 tests/score.py bazel-bin/server/server
```

`bazel-bin/server_tests/tries_test_harness ID` runs one test by its id in `tries.tests.test-list`. With
`SERVER_TESTS_TABLE=1`, `score_table` prints score.py's whole table; with `SERVER_TESTS_EACH=1`, each set prints every
board's verdict. `bazel-bin/server_tests/pipe SERVER FOLDER` runs the pipe test by hand; with `PIPE_REQUESTS=FILE` it
writes every request it sends.

## The data

Each try, and what it has to get, is in a file that both languages read. `tests/refusals.py` and `tests/score.py`
changed only to read them (d097b13): their output, and the requests they sent the server as a recorder caught them
(2,226 lines and 66,143), were the same bytes before and after.

| File | What it holds |
|---|---|
| `tries/refusals/1-example.json`, `2-fused.json`, `3-schematic.json` | `about`, the `boards` (named lists of calls, with `defaults`), and the `sessions`: each a `log` and its `steps`, one to a line |
| `tries/refusals/4-server.json` | what only the server's own code does: a log opened again (`logs`), and text that isn't a request (`texts`) |
| `tries/score/score.json` | score.py's facts: the kinds, the distances and edges in mm, the two known false alarms, the seed and counts, and the boards set's 9 good and 13 bad changes |
| `tries/score/shapes-1.json` … `shapes-10.json` | the 2,000 random pairs score.py drew, in nm, each with its label and its distance from the limit |
| `tries/score/boards.json` | the 88 boards: the change, the label, turned or mirrored, the move, and the order of the edits |
| `tries/score/nudged-1.json`, `nudged-2.json` | the 600 boards with mains plates nudged: each edge moved and its new value, and the label |
| `tries/score/sets.json` | for each set, how many boards and the sha256 of all of them as score.py writes them |
| `given/example.json` | the calls that `example/switched_load.py` makes, one to a line |

A step of a session is one of:

| Step | Means |
|---|---|
| `{"calls": NAME, "with": {..}}` | make every call of a named list, each taken; `example` is the example's calls. A `{"$": KEY}` in a call takes KEY's value from `with`, or else the list's `defaults` |
| `{"call", "args"}` | a call that has to be taken; with `try`, being taken is the check; with `checks`, more checks on its answer |
| `{"try", "call", "says"}` | taken, and the answer holds these words |
| `{"try", "call", "refused"}` | refused with these words, and `describe` the same before and after: two checks |
| `{"try", "call", "answers"}` | taken or refused, and the answer holds these words |
| `{"try", "unwritten"}` | no file with this ending beside the log |

A check in `checks` is `{"try", "has"}`, or a net between resistors: `{"try", "net", "proved", "peak", "low", "high",
"wider"}`, where the net's range has to be `-most` to `most`, and `most` between the worst corner
`peak * low / (low + 2 * high)` and `wider` times it.

score.py still draws its random sets itself, from score.json's seed. `write_tries.py` imports it, runs the same draws,
and writes what they gave to `tries/score/`, with each set's sha256. Run it again after a change to score.py's sets
(2.5 minutes). The Rattle tests rebuild each board from those files and score.json, and fail if a set's sha256 isn't
score.py's.

## What is equal, and how it was checked

A comparison script, kept outside the repository, ran both on 21 December 2026, at 4748f5b:

| Held side by side | Result |
|---|---|
| `given/example.json` and the calls `draw()` makes now | equal |
| refusals.py's output and the pipe test's: 162 checks, their names and order, `162 checks passed`, exit 0 | equal |
| refusals.py's first 154 checks and the in-process tests' | equal |
| every request client.py sent and the pipe test sent: 2,227 lines | equal, byte for byte |
| each of score.py's 2,878 boards: its set, label, name and verdict (the reason, or "taken") | equal |
| score.py's printout: the known false alarms, the table, the score and the exit | equal |
| each set's boards and score.py's sha256 (limits 190, shapes 2,000, boards 88, nudged 600) | equal |

Both give: limits 128 good, 62 bad, 0 misses, 0 false alarms, 1.000; shapes 1,000, 1,000, 0, 1 (known), 0.999;
boards 36, 52, 0, 4 (known), 0.889; nudged 300, 300, 0, 0, 1.000; score 0.889, exit 0.

## What is proved, and what is only tested

Proved (the build fails if a proof does):

- `src/session.rt`, `call`: **a refused call leaves the session as it was** (`unchanged`: the board, its log and the
  files written), and **a call adds at most one line to the log** (`logged`: either the board and the log are both
  as they were, or the log is the old log with one line more). This holds whatever `drawing::api` does, since the
  session changes only on the way out of a call that was taken.
- `src/formula.rt`, `score`: the score is score.py's, `good * bad - alarms * bad - good * misses` over `good * bad`
  in the natural numbers (`exact`); **a checker that refuses every board scores 0, and so does one that accepts every
  board, for any counts** (`refuser`, `accepter`: score.py checks these on each run's counts only); and no score is
  above 1 (`at_most_one`).

Each claim was shown to say something: with a fault planted, the build stops on that claim's goal.

| Planted in | Fault | Goals left open |
|---|---|---|
| `session.rt` | the log line pushed on the way out of a refusal too | `unchanged` |
| `session.rt` | the log line not pushed for a taken edit | `logged` |
| `formula.rt` | the missed boards not taken off | `exact`, `accepter` |
| `formula.rt` | the false alarms not taken off | `exact`, `refuser` |

Only tested:

- That `src/looks.rs` does what `server/src/main.rs` does. It is that file's dispatch, copied, since server/ is a
  binary whose `Session` no other crate can call. The pipe test runs the real server on every refusal try and on 20 of
  score.py's boards, and holds each of those verdicts to the one in process.
- Everything `drawing::api` answers: the refusals, the checks, the voltages. The proofs of `board` and `circuit` cover
  what they cover; these tests check the rest by its answers, as the Python does.
- That the server's own `Session` keeps a refused call out of its log. Neither the Python nor these tests open a log
  again after a refusal, so a server that logged one would pass both. session.rt proves it of the copy only.

## Planted faults

One fault for each kind of try, each planted alone in a copy of the repository made with `git archive` (never in its
tracked files). The copy was built, and refusals.py, score.py and both Rattle tests were run on it; score.py was left
out for five kinds it makes no try of. Then the fault was taken out, the same binaries were built again, byte for byte,
and refusals.py and both Rattle tests passed; score.py passed too, once, at the end (21 December 2026).

Each fault fails a Python test and a Rattle test. score.py passes the wiring and voltage faults: its boards have few
faults of those kinds, as the repository's README says, and refusals.py and `refusals_schematic` catch them.

The faults are in `drawing/` and `server/`, which are unproved. A fault in `board/` or `circuit/` breaks their proofs,
so the build refuses it before any test runs.

| Kind | Planted in | Fault | refusals.py | score.py | tries_test | pipe_test | Taken out |
|---|---|---|---|---|---|---|---|
| numbers | `drawing/src/units.rs` | a 7th decimal of 5 or less is read as 0 | fails: half a nanometre | passes | fails: refusals_example | fails: half a nanometre | all pass, same binaries |
| names | `drawing/src/api.rs` | a name may hold a quote | fails: a name with a quote | passes | fails: refusals_example | fails: a name with a quote | all pass, same binaries |
| nets | `drawing/src/design.rs` | copper on an unknown net goes on the first net | fails: an unknown net | makes no such try | fails: refusals_example | fails: an unknown net | all pass, same binaries |
| spacing | `drawing/src/design.rs` | live nets are checked as neutral | fails: spacing, live to neutral, 2.999 mm | fails: limits 3 misses, 1 false alarm; shapes 122 misses, 24 false alarms; nudged 91 misses, 0 false alarms | fails: refusals_example, score_limits, score_shapes, score_nudged | fails: spacing, live to neutral, 2.999 mm | all pass, same binaries |
| edge | `drawing/src/design.rs` | the board is 1 nm wider and higher in the checks | passes | fails: limits 14 misses, 0 false alarms | fails: score_limits | passes | all pass, same binaries |
| shapes | `drawing/src/design.rs` | a straight track is 0.1 mm narrower in the spacing check | fails: spacing, live to low, 5.999 mm | fails: shapes 71 misses, 1 false alarm | fails: refusals_example, score_shapes | fails: spacing, live to low, 5.999 mm | all pass, same binaries |
| pins | `drawing/src/api.rs` | a pin left out of add_part is let through | fails: a pin left out | passes | fails: refusals_example | fails: a pin left out | all pass, same binaries |
| devices | `drawing/src/api.rs` | a device's source may be blank | fails: a device with no source | passes | fails: refusals_example | fails: a device with no source | all pass, same binaries |
| lists | `drawing/src/api.rs` | a list of edits passes over an edit that is refused | fails: a list with one bad edit | makes no such try | fails: refusals_example | fails: a list with one bad edit | all pass, same binaries |
| one board | `drawing/src/api.rs` | a second new_board replaces the board | fails: a second board | makes no such try | fails: refusals_example | fails: a second board | all pass, same binaries |
| netlist | `drawing/src/design.rs` | a pad with no hole doesn't count as its pin's pad | fails: the example's check is refused, Q1.1 (G) has no pad | fails: boards 0 misses, 36 false alarms; nudged 0 misses, 300 false alarms | fails: refusals_example, refusals_fused, score_boards, score_nudged | fails: the example's check is refused | all pass, same binaries |
| current | `drawing/src/design.rs` | a fuse is read as half its rating | fails: mains copper 0.001 mm too narrow | fails: boards 8 misses, 0 false alarms; nudged 165 misses, 0 false alarms | fails: refusals_example, refusals_fused, score_boards, score_nudged | fails: mains copper 0.001 mm too narrow | all pass, same binaries |
| joints | `drawing/src/design.rs` | a plate carries 0.2 mm past each of its edges | fails: mains copper 0.001 mm too narrow | fails: boards 4 misses, 4 false alarms; nudged 121 misses, 0 false alarms | fails: refusals_example, score_boards, score_nudged | fails: mains copper 0.001 mm too narrow | all pass, same binaries |
| wiring | `drawing/src/schematic.rs` | an input is taken as one with a pull inside | fails: an input left open | passes | fails: refusals_schematic | fails: an input left open | all pass, same binaries |
| voltages | `drawing/src/schematic.rs` | a resistor's tolerance is left out | fails: a net between resistors is proved, and is no more than 2 % wide | passes | fails: refusals_schematic | fails: a net between resistors is proved, and is no more than 2 % wide | all pass, same binaries |
| insulation | `drawing/src/schematic.rs` | every pin of a part is on its first side | fails: the example's check is refused, K1's coil and contact not insulated | fails: boards 0 misses, 36 false alarms; nudged 0 misses, 300 false alarms | fails: refusals_example, refusals_fused, refusals_schematic, score_boards, score_nudged | fails: the example's check is refused | all pass, same binaries |
| log | `server/src/main.rs` | a log whose board breaks the rules still opens | fails: a log with mains moved by hand doesn't open | makes no such try | passes | fails: a log with mains moved by hand doesn't open | all pass, same binaries |
| protocol | `server/src/main.rs` | text that isn't JSON gets an empty result, not an error | fails: bad text '{' | makes no such try | passes | fails: bad text '{' | all pass, same binaries |

The `log` and `protocol` faults are in `server/src/main.rs`, which only the pipe test runs: the in-process tests use
the copy in `src/looks.rs`, and pass. The pipe test runs 20 of score.py's boards, so it misses a fault that only the
others show (`edge`); the in-process tests run them all.

## Tactical calls, and why

1. **The dispatch is copied into `src/looks.rs`.** The task leaves server/ unchanged, and its `Session` lives in a
   binary. The pipe test runs the real one, so a drift between the two shows there.
2. **The example is a copy, `given/example.json`.** A Bazel test can't run `example/switched_load.py`. The
   comparison checks that the copy is still what `draw()` makes.
3. **score.py's random draws are recorded, not ported.** Its sets come from Python's Mersenne Twister through
   `randrange`, `choice`, `random` and `sample`. Porting those byte for byte would be a project of its own; recording
   each draw, with each set's sha256, ties the Rattle sets to score.py's exactly.
4. **The labels are score.py's.** Whether a random pair or a nudged board is good comes from score.py's own exact
   geometry (`square`, `keeps`), which shares no code with the server. It is recorded with each board. A Rattle port of
   `keeps` would be a second judge (Not done).
5. **Numbers are exact millionths (`src/number.rs`).** score.py moves the board by `round(x + dx, 6)`, which on these
   numbers is the exact decimal sum, and writes it with `repr`. The sha256 of all 2,878 boards confirms it.
6. **The data is a crate of its own (`data.rs`).** `include_str!` reads only inside the folder of the crate's root,
   and Rattle can't yet prove a function that holds a string of much more than 48 kB: so each file is at most 30 kB
   and has a function.
7. **Named lists with holes.** The schematic's 27 sessions differ in a few pins each. A list with `{"$": KEY}` holes
   and `defaults` keeps 3-schematic.json at 14 kB, where the calls written out take 97 kB.
8. **In process, a log that won't open stands for exit status 1.** The server stops with 1 when its log doesn't
   replay. The pipe test checks the real status.
9. **The divider check uses exact decimals.** refusals.py works it in floats. The inequalities are the same, and these
   values are far from either bound.
10. **The pipe sends each session's requests at once.** The `run` crate gives a program all its input and takes its
    output whole. No try's request depends on an answer, so each session is made once to record its calls and once
    more to check the answers. The requests are client.py's, byte for byte.
11. **The pipe checks an unwritten file when its session ends.** It fails if a release comes after that check.
12. **Each file's count of checks is fixed in `tests/lib.rs`** (102, 22, 28 and 2, and the 8 of raw text in the pipe
    test, 162 in all), so a step that stopped checking would show.
13. **`score_table` runs only when asked,** since it judges every board a second time. Each set's own test holds
    score.py's rule: no miss, and no false alarm but the known ones.
14. **`pipe.bzl` is a small test rule of its own.** The repository has no `sh_test`; the rule starts the driver with the
    server's path, both from the runfiles.
15. **The pipe's handful of boards:** from each set, the first good and the first bad board, and every board marked
    `[known]`, 20 in all.

## Not done

1. **The real server's `Session` is not proved,** only its copy here. Moving `Session` out of server/main.rs into a
   library both use would let session.rt cover the server itself.
2. **score.py's draws and labels are not ported.** A Rattle `keeps` and `square` would label the boards a second way.
3. **score.py and refusals.py still run,** and `BENCH-IN-RATTLE.md`'s row for them is unchanged: whether to retire
   the Python is for whoever owns that table.
