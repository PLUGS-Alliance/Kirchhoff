# fullrun

The whole run of the twin in Rattle: tests/carry.py, tests/keep.py and tests/spice.py. The twin, rustc and Docker are
started through //run. Nothing here re-implements the twin. The three Python scripts were retired on 21 December 2026,
once these had matched them on a full run (below, and `BENCH-IN-RATTLE.md`); their last version is in git's history.

| Target | Python, until 21 December 2026 | What it does |
|---|---|---|
| `//fullrun:carry` | tests/carry.py | `carry TWIN OUT [--quick]`: the micro-inverter through every station, in order, ending in the verdict on the trip |
| `//fullrun:keep` | tests/keep.py | `keep CARRIED STATIONS RESULTS`: the run put into the results the repository keeps |
| `//fullrun:spice` | tests/spice.py | `spice FOLDER`: ngspice on every deck of a folder, in KiCad's image, through //solver:docker |
| `//fullrun/core` | | the plan, keep's texts, and three proved promises; pure |

Run them from the repository's root (or set `KIRCHHOFF_ROOT`): they find tests/run.json there.

## Where the facts are

Code holds methods; files hold facts. Each fact these scripts held as a literal now has a file:

| Fact | Was | Now |
|---|---|---|
| The steps of the run, their lanes, which runs on the chip, the quick variants, the titles, the folders | carry.py's code | tests/run.json `carry` |
| Which station each step serves | nowhere | tests/run.json `carry.*.station`, checked against bench/stations.json's ids |
| The profiles the run goes through | `spec.default(False).order` | the pinned limits file, through //spec/pinned (unchanged) |
| The design | `DESIGN` | tests/run.json `carry.design` |
| The last word: "0.16 s trip", which station's first line, which line of the circuit's words | carry.py's last print | tests/run.json `carry.verdict`; carry.py reads it too |
| The trip time in the last word, 0.16 s | text in tests/run.json | the limits file's `island` under the default profile; `carry.verdict.limit` names the key and `headline` holds `{limit}`, written as Python's `format(x, 'g')` (`Verdict::headline_with`) |
| The stations whose words are kept, the files copied, where they are looked for | keep.py `TWIN`, `FILES` | tests/run.json `keep`; keep.py reads them |
| The words of a verdict, the top folders that mark a path of this machine (`home`, `tmp`) | keep.py's code | tests/run.json `keep.verdicts`, `keep.paths`; the core writes each as `/NAME/` |
| KiCad's image | spice.py `IMAGE` | engine/engine.json `adapters.solver.image` (it was there already); spice.py reads it |
| How many decks at once | spice.py's `12` | tests/run.json `spice.workers`; spice.py reads it |

## Tactical calls

- **tests/run.json holds carry's plan, and carry.py does not read its steps.** Making carry.py interpret the plan would
  rewrite it, and it is the reference the port is checked against. So the steps have two copies until the Python goes;
  then the file is the only one. keep.py and spice.py did read the file: their change was a swap of constants. carry.py
  read the verdict's block (21 December 2026, the second pass): a swap of constants in its last print. The Python went
  on 21 December 2026, so tests/run.json is now the one copy of the plan; `golden/run.json` is the copy that the golden
  test holds to carry.py's commands, as it was that day.
- **Stations named by each step.** `trip-deep-short` serves `trip`, `trip-deep-motor-short` serves `house` (it is a
  motor's short in the harder house), `heat-deck` and `heat-answer` serve `heat`, `circuit-decks` serves `circuit`. A
  step whose station is not in bench/stations.json stops the run before it starts.
- **The firmware is built in this program** (//firmware_build), not by starting `python3 firmware/build.py`; and ngspice
  runs through //solver:docker in this program, not by starting `python3 tests/spice.py`. So the commands started are
  the twin's, rustc's, git's and Docker's; Python's two `python3` commands have no counterpart.
- **The lanes run beside each other**, all at once, as the Python's thread pool runs them (its default is 24 threads,
  more than the 7 lanes). A cap on twin processes, where the machine is shared, belongs to the caller (a wrapper of the
  twin), not to the plan.
- **keep refuses a station that did not finish.** A findings file with no verdict, a verdict that no station writes,
  no station's name or no list of findings stops keep before it writes anything. keep.py writes verdicts.txt and
  findings.json first and then stops on a KeyError, or keeps a verdict it does not know.
- **spice writes each deck again before it solves it**, because //solver:docker's adapter writes NAME.cir and deletes
  NAME.raw first. The text is the same, so the deck's bytes are; but a stale .raw that ngspice fails to replace counts
  as no answer here, where spice.py would count it as an answer.
- **The working folder decides the root** (//spec/pinned's `root()`), where the Python used its own file's place.
- **A program killed by a signal** has failed (code 128 + signal); Python's negative code fails the same way.

## What is proved, and what is only checked

Proved in AnTT (fullrun/core, `src/*.rt`, checked by a full `bazel build`):

- `pairs::each_profile(profiles, steps)`: every profile runs every step of its lane exactly once, and nothing else runs
  (`times p s result ≡ 1` when `p < profiles` and `s < steps`, else `0`). The profiles' lanes are made from it, so every
  station the data lists for a profile runs exactly once per profile.
- `verdict::all_passed(codes)`: the run passes exactly when every step's code is 0. carry's exit code comes from it.
- `kept::failing(stations)`: keep's failing stations are exactly those whose verdict is fail, in order.

Only checked:

- The plan, keep's texts, the paths' replacement and the summary line, by `#[test]`s against Python's own answers
  (`bazel test //fullrun/core:all`).
- carry, keep and spice against the Python, on a quick run; see "Equal to the Python" below.
- That keep never writes a station that did not finish is enforced by `keep::stations`, which every station passes
  through before a file is written, and tested; it is not proved.

## Equal to the Python

In the repository: `bazel test //fullrun/core:all` holds the plan of tests/run.json against the commands that
tests/carry.py starts, quick and full (golden/quick.json and golden/full.json, taken with a stand-in for
`subprocess.run`): each twin command as many times, in each lane's order, and the same folders built and solved.

By hand, on 21 December 2026, outside the repository: `carry TWIN OUT --quick` and `python3 tests/carry.py TWIN OUT
--quick`, each through a wrapper of the twin, rustc, git and Docker that logs every call and lets at most 4 twin
processes run at once.

| What | Result |
|---|---|
| Commands of the twin, rustc and Docker (OUT written `OUT`) | equal as multisets: 44 twin, 3 rustc, 6 Docker |
| `git show` of the pinned limits | 2 here, 4 in Python: firmware/build.py composes the device again; the build here takes the one carry composed |
| Files written | 212 and 212: 205 byte for byte; the 6 ngspice answers (.raw) equal but for ngspice's `Date:` line; board.txt equal but for the seconds the board station took, which it writes |
| Printed lines | 50 and 50, equal with the seconds masked, both ending `0.16 s trip: FAIL in trip, hydro-quebec, jump, hydro-quebec` and exit code 1 |
| keep on each run's folder | the same 11 files byte for byte, but verdicts.txt's line of the board's seconds |
| keep on a folder whose station did not finish | refuses before it writes; keep.py writes two files, then stops on `KeyError` |
| spice on two decks | the same Docker commands, the same lines but seconds, the same answers but the date |

Again on 21 December 2026, before the Python went, on that day's full run (a6bcdcf, made by `carry`; 40 of 41 stations
passed, and Hydro-Québec's quick trip failed): keep.py and `keep` on its folder, with the circuit stations' folder of
each language, wrote the same 20 files byte for byte (the factory folder's among them), printed the same line and ended with 0, with nothing on stderr. spice.py
and `spice`, each on a copy of the run's 6 decks, printed the same lines but the seconds, and wrote the same answers
but ngspice's `Date:` line (12.6 GB of them). carry itself was not run in Python that day: its plan is held to carry.py's
commands by the golden test.

## Not done yet

- No `bazel test` runs the adapters themselves; their check against the Python is by hand.
