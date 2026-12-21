# classspec: the class specification's scoring, the scorecard and the stations table, in Rattle

This crate holds three graders of the Bench, ported from Python to Rattle:

| Python | Rattle | What it does |
| --- | --- | --- |
| `bench/classspec.py` | `src/judge.rs`, `src/best.rs`, `src/builds.rs`, `cli/classspec.rs` | For each kept design: the Specification as a gate, each of the class's 12 figures of merit beside PLUGS's reference and beside the best so far, and M8 (builds that pass). It writes a `class_spec` block and a stamp into each kept result and prints a table. |
| `bench/scorecard.py` | `src/scorecard.rs`, `cli/scorecard.rs` | Puts each score with its run, how far the twin's word can be taken (the fault sets) and the requirement list with the figure that checks each row into one file for the viewer. |
| `bench/stations_table.py` | `src/stations.rs`, `cli/stations_table.rs` | Writes STATIONS.md from `bench/stations.json` and stage 4's facility in `worlds/test.json`. |

The Python was retired on 21 December 2026, and its callers were switched to these programs. Before it went, each
was run again against its Python on that day's tree (BENCH-IN-RATTLE.md, "Grading and tools: retired").

## Run it

```
BAZEL=bazel
FLAGS="--disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
$BAZEL run $FLAGS //classspec:classspec_cli -- [results/bench]
$BAZEL run $FLAGS //classspec:scorecard -- RESULTS_DIR [--requirements FILE] [--out FILE] [--check]
$BAZEL run $FLAGS //classspec:stations_table [-- --check]
$BAZEL test $FLAGS //classspec:test //classspec:golden_test //classspec:bench_test //classspec:scorecard_live_test
```

Each command takes the same arguments as its Python took and writes the same files. `scorecard --check` is new: it
writes nothing, and fails if the kept scorecard is not what its files make now. `//classspec:scorecard_live_test` runs
it on `results/micro-inverter` in the live tree; it is bench/test.py's `the_scorecard_is_of_this_run`.

## How it is built

- **Ports and adapters.** The core (`src/`) reads no file and starts no program. It reads through the engine's Store port and takes its limits through the Specification port (`engine::ports`, `gates::data::Limits`). It builds a hand-in through the Builder port (`engine::builder::Family`, which is family/'s builder). The three programs in `cli/` plug in the engine's adapters: the disk, and the pinned specification through git. So the stamp names every file that was read, and the golden tests give the core files held in memory.
- **Facts out of code.** Each figure, row id and station name that the graders use is in a data file that both languages read:
  - `bench/classspec.json`: how a hand-in meets each merit, the bounds of the ratio against the best so far, M8's draws, spreads and digits, and the graders the stamp names. Which way each figure is better, and which file holds the weights, are the score's facts, in `engine/engine.json`; the low line is `bench/circuit.json`'s.
  - `bench/scorecard.json`: how the scorecard shows each figure and the station that measures it, the people, the states, the fates of a loop finding, the cuts, the draws of `first_under_any_weights`, Wilson's z, the file names and the graders the stamp names.
  - The class's merit ids and names (M1 to M12) are not copied: both languages read them from PLUGS's class file at the pinned commit. A merit there with no row in `classspec.json` is refused.
  - M8's limits come from the specification (`stage_period`, `switch_on_share`, and `most_line_voltage` through gates/). M8's weight comes from `bench/weights.json` (`diagnostic.builds`).
  - `bench/stations_table.py` had no fact to move. Its text is the table's own. Its limits come from the specification and `worlds/test.json`.
- **The draws.** Both languages now draw M8 and `first_under_any_weights` from the Draw port (xoshiro256** from `stages/draw.py` and `draw/`, with the salts `builds` and `steady`). Before, Python drew them from `random.Random(7)`. This changed four numbers in the Python's own output (commit 04f6a41):
  - M8 of `fable-5-2` rounds 1 and 3: 99.8 % → 100.0 %.
  - M8 of `last-night` and `reference`: 97.6 % → 96.4 %.
  - First under any weights: `opus-5-5-round-3` 0.839 → 0.838, and `reference` 0.161 → 0.162.

  Nothing else changed.
- **The stamp** is the engine's sealed stamp (`engine::stamp::make`). Its first eight fields are the same as Python's `common.stamp()`, and they hold the same values. It also has `profile`, `inputs` (every file read, with its sha256) and `proved` (the graders, and how far each is proved). So its `id` differs from Python's.

## What is equal, and how it was checked

The comparison scripts are outside the repository, in the session's scratch folder (`compare.sh`, `cmp.py`, `bytes.py`). `cmp.py` compares the parsed JSON: the same keys in the same order, an int stays an int, texts are equal, and numbers agree to 1e-12 relative. `bytes.py` checks that each file is byte for byte what Python's `json.dumps(indent=1)` writes, and that it is the Python file once the stamp is swapped for the Python file's stamp.

| Program | Inputs | Result |
| --- | --- | --- |
| classspec | the 10 kept designs in `results/bench/`, each copied twice, one copy for each language | All 10 files are equal, and byte for byte equal once the stamp is swapped. The stamp has three more keys, and its `id` is different. Every number is exactly equal, so the 1e-12 tolerance was not needed. The printed table is the same, apart from the stamp's id. |
| scorecard | `whole-bench-profiles`'s kept results (`results/micro-inverter/` and its requirements) | The same: equal, and byte for byte equal once the stamp is swapped. `first_under_any_weights` (20,000 draws) is equal too. The printed lines are the same. On today's `results/micro-inverter`, both refuse with the same words: "firmware has no figure that starts with: changes after the first start that change the settings profile". |
| stations_table | the repository | STATIONS.md is byte for byte equal (`--check` in both). |

The golden tests in `tests/` hold four of the kept designs and what Python made of them, as described in `tests/lib.rs`. They were made by importing the Python modules on a copy of the files after the classspec run, so they need no Python to run. A changed golden fails the test; this was checked by changing one number.

## What is proved

- `src/hold.rt`: `hold(least, most, x)` is `min(most, max(least, x))` as Python computes it. Its contract says that when `least ≤ most`, the result is between them for every binary64 `x`, including an infinity or a NaN. The build proves it (`proofs/Lib.antt`, by `grind_qf`). So each ratio against the best so far lies in [0.3333333333333333, 1.0] as binary64 numbers.
- `specs/Best.antt` states both indexes over the real numbers. A ratio is a figure beside another one (the reference's, or the best so far), turned so that more is better, then clamped to [lo, hi]. The index is exp(Σ w · ln ratio). The file proves these, for any bounds with 0 < lo ≤ hi:
  - `failed`: a failed gate gives 0.
  - `within`: each ratio lies in [lo, hi]. `best_within` is the same with [1/3, 1].
  - `holds_scores_one`: a design that holds the other figure on every row scores 1 when lo ≤ 1 ≤ hi. `reference_scores_one` is the reference beside itself, with [1/3, 3].
  - `best_scores_one`: when hi = 1, a design at least as good as the best on every figure scores 1. `best_on_every_figure` is the same with [1/3, 1].
  - `never_falls`: the index never falls when one figure improves, or several improve, and the rest stay. The weights must not be below 0.

  `gates/specs/Score.antt` proves the Bench's own score with the ratios given. This file adds the turn and the clamp, and the bound against the best so far.
- What the crate rests on is listed in each stamp's `proved` field. That list comes from `engine/engine.json` and the `stamp` blocks of the two facts files.

## What is not proved yet

- The binary64 index is not proved to be the real formula within some rounding. It uses `ln_nearest`, `exp_nearest` and `1.0 / x`. Only the bounds of each ratio are proved on binary64 numbers.
- M8 (`builds.rs`) and the scorecard's look-ups are checked (memory-safe, no overflow) but not proved against a specification. They are shown equal to Python on the kept data only.
- The three programs are built with `proved = False`. They use the engine's adapters, which start git through `//run`.

## Tactical calls, and why

- **One Draw port for both languages.** The brief asked that the draws go through draw/. Python's Mersenne Twister has no Rattle port, so both languages were moved, and the four numbers above moved with them.
- **Merit ids and names come from the pinned class file.** Then a new merit in PLUGS's specification is refused until someone says how a hand-in meets it. A copy would go stale without notice.
- **A self-contained `specs/Best.antt`.** gates/'s `Score.logsum` and `Score.index` are `pub` but not `unfoldable`, so another crate can't compute with them. Best.antt keeps its own `logsum` and the two lemmas it needs on the logarithm.
- **`hold` has no `requires`.** Its contract is an implication (`least ≤ most → between`), so callers have nothing to prove. `against_best` refuses bounds that are the wrong way round before it calls `hold`.
- **The nearest logarithm and exponential.** Python calls the C library's `log` and `exp`, which give the nearest float on nearly every input. Rattle's `ln` and `exp` may miss by one, but `ln_nearest` and `exp_nearest` never do. `x ** -1` is written `1.0 / x`. C's `pow` can differ from it in the last place, but only on rare inputs. On all kept data every number is equal.
- **Glob order.** Python sorts the kept designs by score, progress and name. Ties keep `Path.glob`'s order, and that is the order the folder lists its files. Two designs by the same model can tie on all three, so the Rattle port keeps the folder's order too (`Store::matching`). It leaves out names that start with a dot, as glob does.
- **A fault set's stations.** Python makes a set of the stations on each fault row, and a set's order rests on string hashes, which change with each run. The Rattle port takes them in the order the row first gives them. On the kept fault sets, Python's output is the same under 15 hash seeds, so no tie there rests on that order.
- **"station".** The data key is `station` (`bench/scorecard.json`'s figures). The output said *room* until 21 December 2026, when the word changed in both languages and in the viewer at once (STATIONS.md says how).
- **Which way each figure is better.** It is in `bench/classspec.json` as `more` or `less`. engine/engine.json holds the same facts for the Bench's own score (bench/score.py did too, until it was retired on 21 December 2026). Those files were outside this work, so the duplication stays. They should read one file.
- **The low line.** The share of the rated voltage taken as the line is written once, in bench/circuit.json (`stations.stage.low_mains`). gates/ and the Rattle `drained` read it there (bench/score.py's `drained` and bench/complete.py did, until 21 December 2026); bench/classspec.json says only which draw is divided by it (`over_low_line`). It was a second copy in `builds.low_line` and a third as the mains draw's `over` until 21 December 2026, all 0.9.
- **The stamp's graders.** The engine filters graders by the kind of run. The class specification is a new kind (`class-spec`, `scorecard`). Each facts file names the engine's crates whose states it takes from engine.json, and adds its own: this crate, draw/ and pyjson/. Python's stamp has no such field.
- **Strings in the golden tests.** Each golden file is under 30 kB and has its own function, because Rattle can't yet prove a function that holds a much longer string.

## Build times

These were measured on this machine with the flags above, the disk cache warm for the other crates and other builds running beside them:

| Target | Time |
| --- | --- |
| `//classspec:classspec` (the library, its contracts and proofs, and Best.antt) | 41 s |
| The three programs | 13 s |
| `//classspec:test` (unit tests) | 95 s |
| `//classspec:golden_test` | 80 s |

Checking `specs/Best.antt` alone with `antt` took 7 s.

Run times: the Rattle classspec takes 16 s against Python's 4 min 20 s. The Rattle scorecard takes 0.1 s.
