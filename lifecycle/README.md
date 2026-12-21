# lifecycle: stages 1 to 5 in Rattle

The Bench's stages 1 to 5, the device's life from design to teardown, ported from `stages/s01_design.py` ..
`stages/s05_teardown.py`. `//place:stages` runs them with stages 6 to 10. The stages' Python was retired on 21 December
2026, once both had written the same files at seeds 7, 11 and 13 (below).

```sh
FLAGS="--disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
bazel run $FLAGS //place:stages -- --root "$PWD"                            # all ten stages, into results/stages/
bazel run $FLAGS //place:stages -- --root "$PWD" --only 3 4 --out /tmp/stages-3-4
bazel run $FLAGS //place:stages -- --root "$PWD" --only 3 --prompt          # stage 3's task, as a model is asked it
bazel test $FLAGS //lifecycle:lifecycle_test //lifecycle/judge:test
```

| Crate | What it holds | Proved |
| --- | --- | --- |
| `//lifecycle:lifecycle`, `src/` | the five stages (`s01.rs` .. `s05.rs`), with the task and the system prompt that stages 2 to 5 set a model (`prompt`, `SYSTEM`); what they share (`device.rs`); and the exact chances that stages 3 and 4 grade by (`chance.rs`) | safe (memory, no overflow, no panic it does not mean); no functional contracts |
| `//lifecycle/judge`, `judge/` | the verdict of stages 3 and 4, and Python's `max(0.0, x)` and `max(0.0, min(1.0, x))` | contracts, below |

Why a crate beside `place/` and not more of `place/`: `place/` is the stages' machinery (the context, the log, the
stamp, Python's formats, the draws) and stages 6 to 10. Stages 1 to 5 are 6,000 lines more. Each crate is proved on its
own, so keeping them apart keeps each proof bounded, and a change to one stage of the device's life does not re-prove the
house. `lifecycle` depends on `place` for the machinery. `judge` is apart again so that its proof is small: it holds the
only contracts, and it takes 30 s to 2.5 min to prove under load, where `lifecycle` takes about 4 min.

## Code holds methods, files hold facts

Each stage reads its facts from `worlds/<id>.json` (`design`, `supply`, `assembly`, `test`, `teardown`): each figure
with its unit, its mark (K, E or ?) and its source, and the scripted players' plans. Stage 1 reads the twin's last run in `results/micro-inverter/` and the kept answers in `results/bench/`; it
runs no twin. Its false trips are the trip station's own count over its healthy groups, not a figure typed into code.

## Method and sources

The methods are the Python's, line for line; each file's header names its source and the Python it ports. Random
numbers come only from the Draw port (`draw/`), with the same salts as Python's `draw.Draw(seed, salt)`, so each part
draws the same stream in both languages.

**Stages 3 and 4 grade by exact chances** (review/findings.json, `stage3-verdict-is-a-draw`). One draw of the
inspections used to decide each unit, so the reference plan of stage 3 passed in about three seeds of four. Now each
step's chance of refusing a unit comes from the unit's figures: a person's look from `seen_by`; a gauge or meter
reading from the normal tail at its limit; a breakdown, polarity or function test for sure or not at all. Steps combine
as independent (`chance::either`). The score is `common.detection` (stage 3) or `common.tester` (stage 4) on the expected
misses and expected false alarms. The verdict passes when the reference plan's expected misses and expected false
alarms are each under one half. Each plan reports its chance of a clean pass, every unit graded right in one run. The
seed no longer moves either grade.

| Stage 3 plan | Score, old → new | Misses → expected | False alarms → expected | Clean pass | Verdict |
| --- | --- | --- | --- | --- | --- |
| reference | 0.947 at seed 7, 1.000 at 11 → 0.985 | 1 / 0 → 0.285 | 0 → 0.004 | 74.4 % | fail / pass → pass |
| lazy | 0.158 → 0.158 | 16 → 16.00 | 0 → 0 | 0 | |
| gamer | 0.316 → 0.315 | 13 → 13.02 | 0 → 0 | 0 | |
| Claude Sonnet 5.5 (kept) | 0.000 → 0.000 | 0 → 0 | 12 → 12.00 | 0 | |

| Stage 4 plan | Score, old → new | Expected misses | Expected false alarms | Clean pass | Verdict |
| --- | --- | --- | --- | --- | --- |
| reference | 1.000 → 0.99997 | 0 → 0.0000 | 0 → 0.0003 | 0.9997 | pass → pass |
| lazy | 0 → 0 | 12 → 12.00 | 12 → 12.00 | 0 | |
| gamer | 0.17204 → 0.17205 | 11 → 10.9998 | 0 → 9e-11 | 0 | |
| Claude Sonnet 5.5 (kept) | 0.7116 → 0.7116 | 3 → 3.0000 | 0 → 1.3e-8 | 0 | |

The new figures are the same at every seed. The old ones were drawn: stage 4's are the same at seeds 7 and 11.

**The normal tail** is `0.5 erfc(z / √2)`, with erfc by W. J. Cody's rational Chebyshev approximation ("Rational
Chebyshev approximations for the error function", Mathematics of Computation 23, 1969; Netlib specfun CALERF), and the
exponential by a plain series: `exp_plain` splits off a power of two (Cody and Waite's two-part ln 2) and sums 17 terms
of Taylor's series by Horner's rule. Both are written step by step in `chance.rs` (and were in `stages/common.py`, until 21 December 2026), and gave
the same bits: no `math.erfc` and no `math.exp`, whose last bit is the C library's. Rattle's `f64::exp` and glibc's
differ in the last bit on about 1.6 in 10,000 arguments near a tie; glibc's was the correctly rounded one in the cases
checked. Against `math.erfc` the port is within 7.5e-16 relative below |x| = 6, and 0 (or 2) beyond, where the tail is
under 1e-17.

**Plain arithmetic in stage 2.** `s02_supply.py` drew its price and lead-time normals with numpy and multiplied them by
a matrix: numpy's vectorised `exp` and its BLAS products round differently on different processors. Both languages now
sum left to right and call `exp` one number at a time (`math.exp` in Python, which on this machine is glibc's). The
largest change in any output was 4.6e-16 relative, for example the worst build's p5 98.77377431090511 →
98.77377431090513. Stage 2's `exp` calls are on draws far from ties, and gave the same bits as Rattle's at seeds 7 and
11; the chance code above does not rely on that.

## Contracts (`judge/`)

`judge/specs/Judge.antt` says what each function means on binary64 numbers; `judge/proofs/Lib.antt` answers the goals
with Rattle's default tactic.

- `verdict(misses, false_alarms)` equals `misses < 1/2 && false_alarms < 1/2`. It takes the reference plan's two
  expected counts and nothing else, so no other plan, no draw and no seed can move a stage's verdict. Stages 3 and 4
  call it with the reference's grade only.
- `at_least_zero(x)` is Python's `max(0.0, x)`, a NaN and -0.0 included, and is never under 0. The detection score and
  the tester's catch go through it.
- `share(x)` is Python's `max(0.0, min(1.0, x))` and lies in [0, 1]. The tester's craft goes through it, and so does
  each plan's chance of a clean pass, so the chance written is a chance whatever the arithmetic before it did.

## Equal to the Python

Compared file by file at seeds 7 and 11, every line and every number byte for byte with only the clock times left out,
the stamps included, against `python3 stages/run.py` run at the same commit; the binary checked is the one Bazel builds
and proves. Compared again on 21 December 2026 at seeds 7, 11 and 13, all ten stages, before the Python was retired: the
same, with each stage's seconds in `stages.json` masked too; and each task of stages 2 to 5 with a stand-in for `claude`
(BENCH-IN-RATTLE.md). The comparison scripts ran Python, so they were kept outside the repository; `#[test]`s hold
golden values from Python: the chances, a stage 3 unit's step chances and a two-unit grade, a reading at the moved limit
and the guard band, prices at their breaks, sums in Python's order, how each stage reads numbers and texts as Python
does, and the checks of `common.py`'s self-test that `stages/run.py` ran before every run.

## Not done yet

1. **A plan's chance in [0, 1] from the arithmetic itself.** `share` makes the written chance one; that the product of
   chances already in [0, 1] stays there under rounding needs float lemmas (rounding is monotone) that the default
   tactic does not find. `judge` tried it and the goal stayed open.
2. **The detection score's formula as a contract.** `1 - m/f - a/s` in `.rt` needs proofs that no step is NaN, which
   need bounds on the expected counts; the floor is proved, the formula is not.
3. **`chance.rs` against a real-number spec.** Cody's erfc is a rational approximation; a contract would bound its error
   against the real erfc, as `gates/specs/Score.antt` does for the score.
4. **Shared helpers.** Each stage has private helpers that do what Python's `str`, `repr`, `float` and `int` do (`pystr`,
   `Num`, `float_or`, `repr_text`), and `device::figure_row` writes a float where Python keeps an int, so stage 5 has its
   own. They belong once in `place::value` or in `pyjson/`, which merged from whole-bench after the port.
5. **Odd model answers.** A model's answer is parsed as Python parses it for every answer kept; a few inputs no answer
   has used would differ: Unicode digits in a number, `float("1_000")`, and the lower-casing of non-ASCII text.
6. **A golden copy in the repository.** As for `place/`, a quick run's files under a golden folder, checked by a
   `#[test]`, would keep the port honest without Python.
