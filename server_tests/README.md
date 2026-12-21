# The drawing server's tests in Rattle

These took over from `tests/refusals.py` and `tests/score.py`. Every try the Python made, the Rattle tests make, from
the same data files, with the same expected refusals and the same scores. On 21 December 2026 both were run again on
that day's tree and matched (below), and the Python was retired, with `write_tries.py`, which recorded score.py's
random draws. The draws stay here as data. `tests/client.py` stays: `tests/kicad.py`, which stays in Python, speaks to
the server through it. Nothing else does: the example went to Rattle the same day (`//example:switched_load`).

The in-process tests call the server's own code: the `drawing_server` crate in `server/session/`, which
`server/src/main.rs` wraps in standard input and output. Its dispatch is proved there (`server/README.md`).

| Target | What it runs | Time |
|---|---|---|
| `//server_tests:tries_test` | 12 `#[test]` functions, in process, against the server's own session: all 165 refusal checks; the four score sets of 2,878 boards, each set made again from its recorded draws with the sha256 recorded for it; each recorded label worked out again by score.py's geometry in Rattle (`src/label.rs`); and six boards made by hand for two parts of that geometry | 0.7 s idle and 14 s at a load average of 55, before the boards made by hand; 9 s with them, at a load average near 50 |
| `//server_tests:pipe_test` | the built `//server:server` over its MCP pipe, as `tests/client.py` speaks to it: all 165 refusal checks, with the same requests byte for byte as refusals.py sent, and 20 of the score sets' boards, each with the verdict it gets in process. The client's side is `pipe/client.rs` (`:pipe_client`), which `//example:switched_load` uses too | 8 s at a load average of 55, and again near 50 |
| `//server_tests:server_tests` | the library, with one proved module (below) | 7 s to build and prove, from the disk cache |
| `//server:drawing_server` | the server's session; building it proves `session.rt`'s three claims | 20 s to build and prove |

The Python took 9 s and 11 min 25 s at a load average of 55, and 2.5 s and 1 min 57 s idle: each of score.py's boards
started a server. On the day it went, at a load average near 85, they took 9 s and 7 min 1 s; the whole table in
process took 2 s.

```sh
BAZEL=bazel
FLAGS="--disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
$BAZEL test $FLAGS //server_tests:tries_test //server_tests:pipe_test
```

`bazel-bin/server_tests/tries_test_harness ID` runs one test by its id in `tries.tests.test-list`. With
`SERVER_TESTS_TABLE=1`, `score_table` prints the whole table, as score.py printed it; with `SERVER_TESTS_EACH=1`, each
set prints every board's verdict. `bazel-bin/server_tests/pipe SERVER FOLDER` runs the pipe test by hand; with
`PIPE_REQUESTS=FILE` it writes every request it sends.

## The data

Each try, and what it has to get, is in a file. Both languages read them while both ran. `tests/refusals.py` and
`tests/score.py` changed only to read them (d097b13): their output, and the requests they sent the server as a
recorder caught them (2,226 lines and 66,143), were the same bytes before and after.

| File | What it holds |
|---|---|
| `tries/refusals/1-example.json`, `2-fused.json`, `3-schematic.json` | `about`, the `boards` (named lists of calls, with `defaults`), and the `sessions`: each a `log` and its `steps`, one to a line |
| `tries/refusals/4-server.json` | what only the server's own code does: a log opened again (`logs`), refused calls kept out of the log (`refused`), and text that isn't a request (`texts`) |
| `tries/score/score.json` | score.py's facts: the kinds, the distances and edges in mm, the two known false alarms, the seed and counts, and the boards set's 9 good and 13 bad changes |
| `tries/score/shapes-1.json` … `shapes-10.json` | the 2,000 random pairs score.py drew, in nm, each with its label and its distance from the limit |
| `tries/score/boards.json` | the 88 boards: the change, the label, turned or mirrored, the move, and the order of the edits |
| `tries/score/nudged-1.json`, `nudged-2.json` | the 600 boards with mains plates nudged: each edge moved and its new value, and the label |
| `tries/score/sets.json` | for each set, how many boards and the sha256 of all of them, as score.py wrote them when the draws were recorded |
| `tries/score/keeps.json` | six boards made by hand, for two parts of the labelling geometry that no recorded board tries (below) |
| `given/example.json` | the calls that `example/switched_load.py` made on 21 December 2026, one to a line: the example of record. `//example:switched_load` draws it over the pipe, and `tests/kicad.py` draws it for KiCad |

A step of a session is one of:

| Step | Means |
|---|---|
| `{"calls": NAME, "with": {..}}` | make every call of a named list, each taken; `example` is the example's calls. A `{"$": KEY}` in a call takes KEY's value from `with`, or else the list's `defaults` |
| `{"call", "args"}` | a call that has to be taken; with `try`, being taken is the check; with `checks`, more checks on its answer |
| `{"try", "call", "says"}` | taken, and the answer holds these words |
| `{"try", "call", "refused"}` | refused with these words, and `describe` the same before and after: two checks |
| `{"try", "call", "answers"}` | taken or refused, and the answer holds these words |
| `{"try", "unwritten"}` | no file with this ending beside the log |

4-server.json's `refused` names a log, the calls that make its board, and `tries`, each a call and the words it has to
be refused with. A server opened again on that log makes the tries. Three checks follow: `each` (each is refused with
its words), `unlogged` (the log's bytes are what they were before), and `same` (a server opened again on the log
describes the board it described before).

A check in `checks` is `{"try", "has"}`, or a net between resistors: `{"try", "net", "proved", "peak", "low", "high",
"wider"}`, where the net's range has to be `-most` to `most`, and `most` between the worst corner
`peak * low / (low + 2 * high)` and `wider` times it.

score.py drew its random sets from score.json's seed with Python's generator, the Mersenne Twister (call 10).
`write_tries.py` imported it, made the same draws, and wrote what they gave to `tries/score/`, with each set's sha256.
Both are retired, so the recorded draws are now the sets: fixed data, like any golden file. The Rattle tests make
each board again from them and score.json, and still hold every set to its sha256 in sets.json. That sha256 was
score.py's; now it checks that the recorded draws, and the way each board is made from them, haven't changed. To
change a set, change its file and its sha256 together, and say why. A board of a new kind goes in a file of its own,
as keeps.json's did, so that the four sets, their counts and the score stay what score.py's were.

The boards in keeps.json are the example as the nudged boards start from it, with edges of its plates moved
(`[the edit's place, the side, the new value]`, as in nudged-N.json) and edits added at the end (`[tool, args]`). They
come in pairs either side of a bound: a NEUTRAL plate on its own (bad: a plate is left over) and one on the NEUTRAL
bridge (good); NEUTRAL's two plates joined by 4.139999 mm by 3 mm (bad: too short a joint) and by 4.14 mm (good); and
by 5 mm by 0.009999 mm (bad) and 0.01 mm (good). `labels_by_hand` works each label out again with `label::keeps`, and
the server's verdict has to agree with it. It does: the server refuses each bad one, as "joined to no pad" or "no
copper wide enough joins them", and takes each good one.

## What is equal, and how it was checked

### Before the Python went, 21 December 2026

On the tree of 0ee42f2, with the server and the tests built there, both languages were run again and held side by
side. The scripts that did it were kept outside the repository: a stand-in for the server that records each server's
input and output to files of its own and runs the real one (call 12), and a wrapper round score.py's `main` that
prints each board's verdict as `SERVER_TESTS_EACH=1` does, changing nothing in score.py.

| Held side by side | Result |
|---|---|
| refusals.py and the pipe test, through the stand-in: every request of the 55 servers, with a line naming each log (2,310 lines) | equal, byte for byte |
| the same servers' answers (2,199 lines) | equal, with the temporary folder's name masked: it is in the 2 lines where a release says where it wrote |
| the names of the checks, in order: refusals.py's, the pipe test's and the in-process tests' | the same 165, and `165 checks passed` |
| refusals.py's printout and the pipe test's first 166 lines | equal, but for the line the server itself writes to standard error when its log won't open, which refusals.py passes on |
| each of score.py's 2,878 boards and `score_table`'s with `SERVER_TESTS_EACH=1`: its set, label, name and verdict (the reason, or "taken") | equal |
| score.py's printout and `score_table`'s: the five known false alarms, the table, `Score: 0.889, the lowest of the four`, exit 0 | equal |
| `write_tries.py` run again in a copy of the tree made with `git archive`: every file it writes (`shapes-1` to `-10`, `boards.json`, `nudged-1` and `-2`, `sets.json` and `given/example.json`) and the committed ones | equal, byte for byte: score.py's draws on that day are the recorded ones, and `example/switched_load.py` still makes `given/example.json` |

So the Rattle tests make every check that the Python made, on the same boards, with the same verdicts. Then the
faults were planted again (below), and the Python was deleted.

### The server, before and after its session moved into a library

A stand-in for the server, kept outside the repository, recorded each server's input and output to files of its own,
and ran the real one. refusals.py, score.py (both as they were at f59bf1d) and the pipe test were run through it,
once with the server built at f59bf1d and once with the server built at 8ec9847, on 21 December 2026. In the
recordings the name of the temporary folder was replaced by one word; nothing else was changed.

| Held side by side | Lines | Result |
|---|---|---|
| refusals.py: every request, every answer and its printout (52 servers) | 2,227 and 2,174 | equal, byte for byte |
| score.py: every request, every answer and its printout (2,878 servers) | 66,143 and 63,265 | equal, byte for byte |
| the pipe test: every request, every answer and its printout (72 servers), and its own record of its requests | 2,910 and 2,837 | equal, byte for byte |

The line counts include one line naming the log for each server. The server built from the scratch copy of a53ec2a,
with its planted faults taken out, has the same sha256 as the one built in the worktree.

### The Python and the Rattle tests, after the new tries

With the tries of `refused` added (a53ec2a), refusals.py's 55 servers and the first 55 of the pipe test's (before its
20 boards) were recorded the same way: 2,310 lines of requests and 2,254 of answers, counted as above, equal byte for
byte. Each makes
165 checks, the same names in the same order, and so does the in-process test.

### Before the server's session was a library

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
boards 36, 52, 0, 4 (known), 0.889; nudged 300, 300, 0, 0, 1.000; score 0.889, exit 0. They still do.

## What is proved, and what is only tested

Proved (the build fails if a proof does):

- `server/session/src/session.rt`, `call`, the server's own dispatch of a tool call (in `//server:drawing_server`):
  - `unchanged`: **a call refused by the rules leaves the session as it was**: the board, the log and the files
    written.
  - `kept`: **no refused call changes the board or the log**, even one refused because the disk wouldn't take a file.
  - `logged`: **a call either leaves the board and the log as they were, or adds exactly one line to the log.**

  These hold whatever `drawing::api` answers and whether the disk takes a write. The log in them is the session's
  list of the lines it appended; on disk each line goes to the file through `append` alone, which adds it to that list
  only once the file has taken it.
- `src/formula.rt`, `score`: the score is score.py's, `good * bad - alarms * bad - good * misses` over `good * bad`
  in the natural numbers (`exact`); **a checker that refuses every board scores 0, and so does one that accepts every
  board, for any counts** (`refuser`, `accepter`: score.py checks these on each run's counts only); and no score is
  above 1 (`at_most_one`).

Each claim was shown to say something: with a fault planted, the build stops on that claim's goal. The faults in
`session.rt` were planted in the worktree, one at a time, built, and taken out before any commit; those in
`formula.rt` were planted before this change.

| Planted in | Fault | Goals left open |
|---|---|---|
| `server/session/src/session.rt` | a line pushed on the log on the way out of an edit refused by the rules | `unchanged`, `kept` |
| `server/session/src/session.rt` | the line not appended for a taken edit | `logged` |
| `server/session/src/session.rt` | the board kept before its line is in the log, so a disk that refuses the line leaves the board changed | `kept`, `logged` |
| `server/session/src/session.rt` | a file noted as written on the way out of a refusal by the rules | `unchanged` |
| `formula.rt` | the missed boards not taken off | `exact`, `accepter` |
| `formula.rt` | the false alarms not taken off | `exact`, `refuser` |

Only tested:

- That the log file holds what `server/session/src/files.rs` writes. That is the disk's part.
- That `call` writes to disk only through `append` and `files::write_all`. The crate calls `drawing`, which is in
  Rattle's Rust dialect and so unconfined: Rattle would let `call` do other IO, and proves only what it does to the
  session. The `refused` tries now cover this end to end: they reopen the log after refused calls, over the pipe
  and in process.
- `server/src/main.rs`, which reads each line and writes each answer, and `protocol.rs`, the MCP messages. Only the
  pipe test runs main.rs, and `tests/kicad.py` through `tests/client.py`; the in-process tests run protocol.rs's
  reading of a line too.
- Everything `drawing::api` answers: the refusals, the checks, the voltages. The proofs of `board` and `circuit` cover
  what they cover; these tests check the rest by its answers, as the Python did.
- The labels of score.py's random pairs and nudged boards: `src/label.rs` works them out again with score.py's
  geometry, `square` and `keeps`, and `labels_shapes` and `labels_nudged` hold each to the recorded one;
  `labels_by_hand` does the same for the six boards made by hand. Tested, not proved.

## Planted faults

### With the Python, before it went

One fault for each kind of try, each planted alone in a copy of the repository made with `git archive` (never in its
tracked files). The copy was built, and refusals.py, score.py and both Rattle tests were run on it; score.py was left
out for five kinds it makes no try of. Then the fault was taken out, the same binaries were built again, byte for byte,
and refusals.py and both Rattle tests passed; score.py passed too, once, at the end (21 December 2026).

Each fault fails a Python test and a Rattle test. score.py passes the wiring and voltage faults: its boards have few
faults of those kinds, as the repository's README says, and refusals.py and `refusals_schematic` catch them.

The faults are in `drawing/` and `server/`, outside the proofs. A fault in `board/` or `circuit/` breaks their proofs,
so the build refuses it before any test runs, and so does one in `server/session/src/session.rt` (above).

The table's rows were run before this change, at 4748f5b, except the last three, which were run at a53ec2a in a copy
made the same way. `log` and `protocol` were planted again there, in the files they now live in. For those three
rows score.py was not run: it makes no such try. With each taken out, the copy built the same server, byte for byte,
as the worktree (the same sha256), and refusals.py and both Rattle tests passed.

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
| log | `server/session/src/dispatch.rs` (before: `server/src/main.rs`) | a log whose board breaks the rules still opens | fails: a log with mains moved by hand doesn't open | makes no such try | fails: refusals_server (before: passed) | fails: a log with mains moved by hand doesn't open | all pass, same binaries |
| protocol | `server/session/src/protocol.rs` (before: `server/src/main.rs`) | text that isn't JSON gets an empty result, not an error | fails: bad text '{' | makes no such try | fails: refusals_server (before: passed) | fails: bad text '{' | all pass, same binaries |
| refused calls logged | `server/session/src/protocol.rs` | a refused edit is written to the log too, after the call, outside the proved `call` | fails: a refused call adds nothing to the log | makes no such try | fails: refusals_server | fails: a refused call adds nothing to the log | all pass, same binaries |

Before this change the in-process tests used a copy of the server's dispatch, so the `log` and `protocol` faults
passed them; now they run the server's own code and fail. The last fault passed every test before this change: the
old refusals.py (162 checks) and the old pipe test (162 checks and 40 of boards) both pass against a server built with
it. The pipe test runs 20 of score.py's boards, so it misses a fault that only the others show (`edge`); the
in-process tests run them all.

The label port was shown to bite too: each fault planted alone in `src/label.rs`, in the worktree, built, and taken
out. Then no recorded board tried the last two rows; the boards made by hand were added for them (below).

| Fault in `src/label.rs` | labels_shapes | labels_nudged |
|---|---|---|
| a point beyond a side's far end measured to the side's line, not its end | fails: pair 9 is not within 0.5 mm of its limit | fails: LOAD y0 by -0.938 |
| shapes told apart along x and y only, not the two diagonals | fails: pair 11 is not within 0.5 mm of its limit | passes |
| a plate's width not checked | passes | fails: LOAD x0 by 0.932; NEUTRAL y1 by -0.187 |
| a pad need not lie whole on its net's joined plates | passes | fails: EARTH y1 by 0.301; LOAD y1 by 0.518; NEUTRAL y0 by 1.002 |
| no plate may be left over: not checked | passes | passes |
| two plates join with any overlap of 0.01 mm, however short | passes | passes |

### The Rattle tests alone, the day the Python went

The same 19 faults and the 6 in `src/label.rs`, each planted alone in a copy of the working tree at 31b0c73 (call 28),
never in tracked files. For each, the copy built the server and both tests, `bazel test` ran
`//server_tests:tries_test` and `//server_tests:pipe_test`, and refusals.py was run on the built server; then the
fault was taken out. The copy built with no fault, before the first and after the last, gave the server, the pipe
driver and the test harness the same sha256 as the worktree's build, and every test passed (21 December 2026).

Every one of the 25 faults fails `tries_test`, and 18 of the 19 in the server fail `pipe_test` too: `edge` shows only
in the score sets, as before. Each fails refusals.py with the same check as in the table above, and each score set
fails with the same misses and false alarms as score.py counted there, so each fault is of the same kind as before.
Two tests catch more than they did: `refusals_server`, since the `refused` tries (a53ec2a) make calls of those kinds,
and `labels_by_hand`, whose boards the server judges too.

| Kind | tries_test fails | pipe_test | refusals.py |
|---|---|---|---|
| numbers | refusals_example: half a nanometre | fails: half a nanometre | fails: half a nanometre |
| names | refusals_example: a name with a quote | fails: a name with a quote | fails: a name with a quote |
| nets | refusals_example, refusals_server: an unknown net | fails: an unknown net | fails: an unknown net |
| spacing | refusals_example, refusals_server, score_limits (3 misses, 1 false alarm), score_shapes (122, 24), score_nudged (91, 0) | fails: spacing, live to neutral, 2.999 mm | fails: spacing, live to neutral, 2.999 mm |
| edge | score_limits (14 misses, 0 false alarms) | passes | passes |
| shapes | refusals_example, refusals_server, score_shapes (71 misses, 1 false alarm) | fails: spacing, live to low, 5.999 mm | fails: spacing, live to low, 5.999 mm |
| pins | refusals_example: a pin left out | fails: a pin left out | fails: a pin left out |
| devices | refusals_example: a device with no source | fails: a device with no source | fails: a device with no source |
| lists | refusals_example, refusals_server: a list with one bad edit | fails: a list with one bad edit | fails: a list with one bad edit |
| one board | refusals_example, refusals_server: a second board | fails: a second board | fails: a second board |
| netlist | refusals_example, refusals_fused, score_boards (0 misses, 36 false alarms), score_nudged (0, 300), labels_by_hand | fails: the example's check is refused, Q1.1 (G) has no pad | fails: the same |
| current | refusals_example, refusals_fused, score_boards (8 misses, 0 false alarms), score_nudged (165, 0), labels_by_hand | fails: mains copper 0.001 mm too narrow | fails: mains copper 0.001 mm too narrow |
| joints | refusals_example, score_boards (4 misses, 4 false alarms), score_nudged (121, 0), labels_by_hand | fails: mains copper 0.001 mm too narrow | fails: mains copper 0.001 mm too narrow |
| wiring | refusals_schematic: an input left open | fails: an input left open | fails: an input left open |
| voltages | refusals_schematic: a net between resistors is proved, and is no more than 2 % wide | fails: the same | fails: the same |
| insulation | refusals_example, refusals_fused, refusals_schematic, score_boards (0, 36), score_nudged (0, 300), labels_by_hand | fails: the example's check is refused, K1's coil and contact not insulated | fails: the same |
| log | refusals_server: a log with mains moved by hand doesn't open | fails: the same | fails: the same |
| protocol | refusals_server: bad text '{' | fails: bad text '{' | fails: bad text '{' |
| refused calls logged | refusals_server: a refused call adds nothing to the log | fails: the same | fails: the same |

| Fault in `src/label.rs` | labels_shapes | labels_nudged | labels_by_hand |
|---|---|---|---|
| a point beyond a side's far end measured to the side's line, not its end | fails: pair 0 is not within 0.5 mm of its limit | fails: LIVE_FUSED x0 by -0.451 | fails: a NEUTRAL plate on the NEUTRAL bridge |
| shapes told apart along x and y only, not the two diagonals | fails: pair 11 | passes | passes |
| a plate's width not checked | passes | fails: LOAD x0 by 0.932; NEUTRAL y1 by -0.187 | passes |
| a pad need not lie whole on its net's joined plates | passes | fails: EARTH y1 by 0.301; LOAD y1 by 0.518; NEUTRAL y0 by 1.002 | passes |
| no plate may be left over: not checked | passes | passes | fails: a NEUTRAL plate on its own, beside LOAD |
| two plates join with any overlap of 0.01 mm, however short | passes | passes | fails: NEUTRAL's joint 4.139999 mm by 3 mm |

The first row's first failures differ from the earlier run's (pair 9, LOAD y0): that fault was written again, and
leaves out the far end's case wholly. The pipe test and refusals.py pass every fault in `src/label.rs`: neither reads
it.

## Tactical calls, and why

1. **The session is a library in `server/`, `server/session/`, named `drawing_server`.** The server and these tests
   both depend on it, so the in-process tests and the proof are of the server's own code, and the copy (`looks.rs`,
   `session.rt` here) is gone. Its `specs/` and `proofs/` sit at `server/`'s root, since Rattle names a module by its
   path from the package.
2. **The MCP messages moved too** (`protocol.rs`). `main.rs` now only opens the log and moves lines, so the
   in-process tests run the server's own reading of a line, and `4-server.json`'s raw text runs in process as well.
3. **The log in the claims is a list the session keeps** (`Session::log`), of the lines this run appended. The server
   keeps it too, a line's bytes for each edit taken. The only code that writes the file, `append` in `session.rt`,
   adds a line to the list once the file has taken it. A trait with a ghost member, or Rattle's IO contracts
   (`std::fs::logged`), would say more, at much more cost, and Rattle still couldn't rule out other IO in `call`
   while `drawing` is unconfined.
4. **A refusal is `Rules` or `Disk`.** A release whose second file can't be written has written its first, so "a
   refused call leaves everything as it was" holds for refusals by the rules, and "the board and the log" for every
   refusal. The server says both as `Refused: ` and the text, as before.
5. **Each answer is the server's, byte for byte.** `look` keeps the server's order: the copy had checked for a board
   before the tool's name, so with no board an unknown tool got "there is no board yet" there, where the server says
   "there is no tool". No try made that call. A release now works out its three files before it writes the first; the
   answers, and which files are written when a write fails, are as before.
6. **`written` holds paths, not contents.** The tests ask only whether a file was written.
7. **The tests' session holds the log in memory** (`on_disk` false). On disk, score.py's 2,878 boards would sync the
   log once for each edit.
8. **The refused calls are made by a server opened again on the log**: one server makes the board, a second makes
   the refused calls, a third opens the log. The pipe gives each server all its input at once, so it can read the log
   only between servers, and refusals.py does the same so that their requests stay equal. In process, "opened again"
   is the server's `replay` of the lines held.
9. **Seven refused calls, one of each kind:** spacing, an edge, off the board, an unknown net, a list with a bad edit,
   a second board, and a tool that isn't there, which is no edit.
10. **score.py's random draws stay recorded, not ported.** Python's `random.Random` is the Mersenne Twister
    (MT19937), and `randrange`, `choice`, `random` and `sample` are Python's own ways of using its words. The one
    generator in `draw/`, xoshiro256** seeded by SplitMix64, gives other numbers, so no draw of score.py's can be
    matched with it. Matching them would mean a second generator in Rattle, MT19937 with Python's methods. Each set is
    still held to the sha256 that score.py's boards had (call 24).
11. **The labels are worked out again, exactly** (`src/label.rs`). score.py's `Fraction` is the same rational number
    here, `top / bottom`, held against a whole bound by comparing `top` with `bound * bottom` in 128 bits: on a board
    of 100 mm a top is at most about 4e32, and i128 holds 1.7e38. The "known" mark of a pair is worked out exactly
    too, where score.py uses a float square root; all 2,000 marks agree.
12. **The recorder** is a stand-in for the server that writes each server's input and output to files of their own,
    numbered by start, and runs the real one. `tee -p` keeps recording input after a server that stops at once has
    stopped, so the log moved by hand has its request recorded every time. On 21 December the stand-in ran that `tee`
    outside the pipeline it waits for: refusals.py waits for a server that won't open its log to stop, and it would
    otherwise wait for the `tee` too, which waits for refusals.py.
13. **The data is a crate of its own (`data.rs`).** `include_str!` reads only inside the folder of the crate's root,
    and Rattle can't yet prove a function that holds a string of much more than 48 kB: so each file is at most 30 kB
    and has a function.
14. **Named lists with holes.** The schematic's 27 sessions differ in a few pins each. A list with `{"$": KEY}` holes
    and `defaults` keeps 3-schematic.json at 14 kB, where the calls written out take 97 kB.
15. **In process, a log that won't open stands for exit status 1.** The server stops with 1 when its log doesn't
    replay. The pipe test checks the real status.
16. **The divider check uses exact decimals.** refusals.py works it in floats. The inequalities are the same, and
    these values are far from either bound.
17. **The pipe sends each session's requests at once.** The `run` crate gives a program all its input and takes its
    output whole. No try's request depends on an answer, so each session is made once to record its calls and once
    more to check the answers. The requests are client.py's, byte for byte.
18. **The pipe checks an unwritten file when its session ends.** It fails if a release comes after that check.
19. **Each file's count of checks is fixed in `tests/lib.rs`** (102, 22, 28 and 13, 165 in all), so a step that
    stopped checking would show.
20. **`score_table` runs only when asked,** since it judges every board a second time. Each set's own test holds
    score.py's rule: no miss, and no false alarm but the known ones.
21. **`pipe.bzl` is a small test rule of its own.** The repository has no `sh_test`; the rule starts the driver with
    the server's path, both from the runfiles.
22. **The pipe's handful of boards:** from each set, the first good and the first bad board, and every board marked
    `[known]`, 20 in all.
23. **Numbers are exact millionths (`src/number.rs`).** score.py moves the board by `round(x + dx, 6)`, which on these
    numbers is the exact decimal sum, and writes it with `repr`. The sha256 of all 2,878 boards confirms it.

Made when the Python was retired, 21 December 2026:

24. **The recorded draws stay as data, and so does each set's sha256.** With score.py gone, nothing draws the sets
    again: the files in `tries/score/` are the sets, as golden files are. The sha256 is kept, not dropped, because it
    still says something: that the files and the way `src/score.rs` makes each board from them haven't changed, byte
    for byte. A set's sha256 changes only with its file, and on purpose.
25. **`tests/client.py` stays.** `tests/kicad.py` stays in Python (KiCad's files are read only through `pcbnew`) and
    speaks to the server through it. `example/switched_load.py` used it too, until it went to Rattle later that day.
26. **`given/example.json` is the example of record.** `write_tries.py` checked it against `example/switched_load.py`'s
    `draw()` when it ran, last on 21 December. When the example went to Rattle the same day, its twin,
    `//example:switched_load`, came to read this file, and so did `tests/kicad.py`: the example's calls are written
    once, here.
27. **The boards made by hand are a file and a test of their own** (`keeps.json`, `labels_by_hand`), not more rows of
    nudged-N.json, so that the four sets, their counts, their sha256 and the score stay score.py's. Each comes in a
    pair either side of its bound, so a fault that moves the bound either way fails one of them. The server is asked
    too, and agrees, so the test also holds the server's own joints to the same bounds.
28. **The faults were written again, not copied.** The earlier patches weren't kept, so each was planted again from its
    row's words, in a copy of the working tree at 31b0c73 (the boards made by hand in, comments reworded, the Python not
    yet deleted), made with `git ls-files` and `tar`. refusals.py was run on each too, to show the fault is of the same
    kind as before: it fails with the same check as in the earlier table. score.py was not run again: it takes 7 minutes
    a fault at that load, and the earlier table says what it caught.

## Not done

1. **That `call` does no other IO is not proved.** Rattle proves what it does to the session; the `drawing` crate is
   in the Rust dialect, so `call`, which calls it, may do IO, and only the tests show that it writes the log through
   `append` alone. A confined `drawing`, or IO contracts on `files.rs`, would close it.
2. **`files.rs` and `main.rs` are not proved.** They are the disk and the pipe: about 90 lines.
3. **score.py's draws are recorded, not ported** (calls 10 and 24). New random sets would have to be drawn in Rattle,
   with `draw/`'s xoshiro256**, and every set and its sha256 would change: that is for whoever owns the sets to
   decide.
4. **The labels are tested, not proved.** Each part of `keeps` is now tried by some board: the last two by the boards
   made by hand.
