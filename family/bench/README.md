# bench/test.py in Rattle

`bench/test.py`'s 14 tests, as `#[test]` functions beside the crates they check. 13 are ported; the Python stays.

| Test | Where | Planted fault (in both languages) |
|---|---|---|
| units | `gates/bench` | `u` read as 1e-5 |
| noise_has_a_margin | `gates/bench` | a margin in dB taken over 10, not 20 |
| the_reference_is_whole | `family/bench` | the reference hand-in without RV1 |
| last_night_lacks_its_relays | `family/bench` | the contacts' functions named "switch" in functions.json |
| names_dont_matter | `family/bench` | the board's mark `.B` for `_B` |
| a_fuse_in_each_line | `family/bench` | the hand-in's fuse type taken for the main fuse |
| the_control_board_holds | `family/bench` | the touch current 0.5 nA for 0.5 mA in board.json |
| two_switches_may_share_a_place | `family/bench` | eight switches to a pair for four |
| the_faults_that_got_through_once | `family/bench` | set 1's missed F04 marked sound |
| a_part_on_the_controls_ground_is_in_the_deck | `family/bench` | no resistor counts as a tie (board.json `ties` 0) |
| the_scorecard_adds_up | `classspec/bench` | the loss weight 0.45 for 0.35 |
| a_requirement_names_a_figure_that_is_there | `classspec/bench` | the trip station's "longest island" renamed |
| a_planted_number_keeps_its_source | `faults/tests` | a control number's mark and source dropped |
| the_scorecard_is_of_this_run | Python only | |

Each fault was planted alone, on the Python side in a copy of the repository, on the Rattle side in the code or in the
test's copy of the file; each test failed in both, and passed again when the fault was taken out (21 December 2026).
Where Python reads a figure from its code and Rattle from a file (the board's mark, the main fuse's type, the switches
to a pair), the same fault was planted in each one's place for it.

The tests in `family/bench` build a hand-in or derive a device first, so they live with the builder and its data, and
call gates/, faults/, circuit_stations/ and engine/ for the rest. `given/` holds copies of the live files bench/test.py
reads, as they were on 21 December 2026; `gates/tests/limits.json` matched `bench/spec.py limits` that day.

`the_scorecard_is_of_this_run` stays in Python. It checks that the kept `results/micro-inverter/scorecard.json` is what
the program makes now of the live files. A Bazel test sees only pinned copies, so it could not see a stale file.

```sh
BAZEL=/home/david/.cache/bazelisk/downloads/sha256/7f775b54bbec487efaf0f49ccda1d2ed02cd34f582edfdd6aeeec76e39ef585c/bin/bazel
FLAGS="--disk_cache=/home/david/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
$BAZEL test $FLAGS //gates:bench_test //family:bench_test //classspec:bench_test //faults:golden_test
```
