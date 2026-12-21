# The control code

The inverter's control code: whole numbers alone, as a small chip runs it 20,000 times a second. `src/` has the code and its contracts, `specs/` what the contracts say, and `proofs/` why the code keeps them. A build of `//control` is the verdict, and it fails if one proof is missing. [`firmware/`](../firmware/README.md) puts the same code on the chip.

| File | What it does |
|---|---|
| `src/guard.rt` | The trip decision for each reading of the mains: feed, trip or pause |
| `src/jump.rt` | The fast stop when the voltage jumps |
| `src/relay.rt` | The two relays at the mains |
| `src/track.rt` | The panel's best voltage |
| `src/wave.rt` | Measures the mains, puts each half-cycle in its class, and shapes the current |

## What the guard promises

Each reading is a half-cycle of the mains, or 11 ms with no crossing of zero. `judge` puts it in one of seven classes: good, low, high, aside (out of the frequency's own window, judged on the mean of 32 cycles), far, sag and swell. Sag and swell pause where the profile says so. Each band keeps its own count of readings in a row: under `low`, from `high` on, aside, far out and under `least`. `take` is proved to be `next` of [`specs/Lib.antt`](specs/Lib.antt), and these are proved of `next` for any profile's `Limits`. So each of the four profiles keeps them, and nothing is proved four times.

| Promise | What it says |
|---|---|
| `NeverMisses` | `far + 1` far readings in a row trip it, whatever came before |
| `NeverCriesWolf` | While readings are good, a guard that hasn't tripped doesn't trip |
| `ForgivesShort` | After a good reading, `far` far readings or fewer don't trip it, if the near limit isn't shorter. Since far readings have their own count, the near limit no longer matters, and the statement is kept as it was |
| `StaysOff` | From any reading that isn't good, it takes more than `wait` good ones in a row to start again |
| `NeverMissesBand` | One more reading of a class than the profile allows trips it, whatever came before |
| `RidesThrough` | After a good reading, as many readings of a band as the profile allows don't trip it |
| `PausesWhen` | After a reading, it pauses just when the reading's class asks for a pause |
| `RunTrips`, new | A run trips it whatever its mix. Readings that aren't good, of any classes, pauses too, trip it once the run is longer than the most that the profile allows of any class in it, whatever came before |
| `EachTrips`, restated on 21 December | Each band within its own time, reading by reading. A reading that isn't good trips it once as many readings stand right before it as its own class allows, none of them good and none of a class allowed more, whatever came before. Until then it said any readings that aren't good, and so held a stray far reading in a long run aside to the far count: that is how the guard tripped at 61.61 Hz after 25.5 s. As restated it follows from `RunTrips` |
| `OnlyGoodRestarts`, new | Nothing but good restarts it. After any reading that isn't good, a pausing one too, a tripped guard stays tripped, and its count of good readings is back at zero |
| `GoodRestarts`, new | `wait + 1` good readings in a row leave it running, from any guard |
| `PauseEnds`, new | A pause never outlasts `far + 1` readings with no crossing of zero while the voltage stands at the touch limit or over. They trip it, whatever came before, and it doesn't pause. Restated on 21 December only to give each reading a mean cycle too |
| `Stays`, new on 21 December | Each band not before its own time, nor any mix of them. After a good reading that leaves it running, whether it ran before or starts again with it, the guard stays running through any run in which no stretch of readings is longer than the most that each class in it allows. With `RunTrips` it is exact: it trips just when a stretch with no good reading in it is longer than the most that any class in it allows. Asked first of a guard that ran before alone, it let 71 copies through in the trial below: they start again with a count left over |

### Why the new ones

On 20 December a trial for PLUGS's research made every copy of a small guard with one step that goes wrong. Of 1,386 copies, 577 kept the four theorems that the guard had then, and 331 of those were unsafe: some readings leave the copy running where the right guard has tripped. Kirchhoff's own guard was right all along, for `take` is proved to be `next`. The promises matter when somebody else writes a guard and we have to judge it.

The guard has seven classes, a pause and a count for each band now. The same trial on `next`, with seven readings, and the outside seeing whether it has tripped and whether it pauses. The trial is [`trials/seven.rs`](trials/seven.rs): `bazel run //control/trials:seven`, with six limits after `--` (far, near, above, aside, sag and wait), or none for the three sets below. Each step of its machines is the guard's own `Guard::take`, which is proved to be `next`, so it counts the guard itself. Until 21 December it was `trials/seven.py`, which wrote `next` again in Python; on that day both printed the same table, byte for byte, at its three sets and at twelve others, on the guard with one count. On the same day the guard got a count for each band, and the trial asks `EachTrips` as restated and `Stays` too. At the limits far 3, near 6, above 4, aside 8, sag 2 and wait 5, the smallest machine has 169 states, and 198,744 copies have one wrong step. The guard with one count had 29 states and 5,684 copies, and its figures stand after the arrow:

| A copy has to keep | Copies that do | Unsafe ones of those |
|---|---|---|
| The trial's four theorems | 159,751 ← 3,825 | 112,011 ← 2,518 |
| The seven theorems before these | 58,901 ← 1,569 | 39,836 ← 1,030 |
| The seven, and `RunTrips` | 21,160 ← 934 | 2,095 ← 395 |
| The seven, and `OnlyGoodRestarts` | 56,387 ← 1,131 | 37,322 ← 592 |
| The seven, `RunTrips` and `OnlyGoodRestarts` | 19,065 ← 569 | 0 ← 30 |
| The seven, `RunTrips` and `EachTrips` | 21,160 ← 904 | 2,095 ← 365 |
| The seven, `RunTrips`, `EachTrips` and `OnlyGoodRestarts` | 19,065 ← 539 | 0 ← 0 |
| All of them, `GoodRestarts` too | 19,043 ← 517 | 0 ← 0 |
| All of them, and `Stays` | 0 | 0 |

With a count for each band, `RunTrips` and `OnlyGoodRestarts` leave no unsafe copy, where they left 30. `EachTrips` as restated adds nothing to `RunTrips`: its run keeps within the count of the reading after it, so with that reading the run is longer than the most that any class in it allows. It is kept, for its proof takes the bands one by one. With `Stays`, no copy keeps all the promises: from outside, they tell this guard from every copy with one wrong step. The two smaller sets of limits give the same shape: 114 and 130 unsafe copies with `RunTrips`, 0 with `OnlyGoodRestarts` too, and no copy through with `Stays`. These are counts at small limits, not at a profile's.

**How we read the trial's wording with seven classes, on 20 December.** The trial asked that "near or far readings in a row trip it". With seven classes, all of them share one count, and each judges it by its own limit. So we read it as `RunTrips`: a run longer than the largest count that any class in it allows. That is what was asked, and it leaves 30 unsafe copies above. They skip one class's own limit once, and still trip within the run's largest count. `EachTrips` asks each reading to keep its own class's limit, and then none is left. Both are proved, and `RunTrips` follows from the same steps. A far reading counts against `near` in a mix, as `allowed` says. `far` bounds a run of far readings alone, which `NeverMisses` says: any other class starts the far count again, so in a mix `far` bounds nothing. With far 3, sag 5 and near 190, the run far, far, sag, far, far, far is longer than 5, and neither count is full. Since 21 December each band keeps its own count, and counts the readings of every class allowed no more than it, so that run fills the sag band at its sixth reading. The trial above runs on that guard.

### Faults that keep `take ≡ next`

[`//planted:control`](../planted/README.md) (`bazel-bin/planted/control OUT [PART ...]`, from tests/control.py, retired on 21 December 2026) plants faults in the code and looks whether a proof or a station refuses each. Some change the specification's `next` and `guard.rt` alike, so that the code still keeps its contract, and only the promises can refuse them. The first two were written on 20 December for the guard with one count, and were rewritten for the guard of 21 December; the other four are new with it. The stations run BC Hydro's profile, which neither pauses nor has a band between its windows, so the promises refuse all six. A station sees only the last one, below.

| Fault | Where the build of `//control` fails | Which promise is then false |
|---|---|---|
| A pausing reading starts a tripped guard again | `out_stays`: a sag reading leaves a tripped guard running | `OnlyGoodRestarts` |
| A pause begins the count under `low` anew | `out_count`, the step that every band's count takes, in `run_band`, `rides` and `stays_from` | `RunTrips` and `EachTrips`: low and sag readings by turns never trip it |
| A reading counts only in its own band | `run_band`, `rides` and `stays_from`, where a band counts a class allowed fewer | `RunTrips` and `EachTrips`: far and low readings by turns never trip it |
| A reading of a class allowed more leaves a band's count as it was | `stays_from` alone | `Stays` alone: low readings, one aside reading, and low readings again trip it, though no stretch is longer than its classes allow |
| A good reading leaves the count aside as it was | `good_count` | `RidesThrough` and `Stays` |
| A far reading is allowed as many as one under `low` | `out_count`, `out_fills` and `out_quiet` at far readings | `NeverMisses` and `PauseEnds` |

## Each band its own count, and the mean

Gap 28 of [`GAPS.md`](../GAPS.md), on 21 December. Under Hydro-Québec's profile the band from 61.5 to 61.7 Hz counts 15,000 readings, about 2 minutes. On the chip's model a cycle is read 0.07 Hz or more off now and then, so a stray cycle inside 61.5 Hz started the count again, and at 61.57 Hz the inverter never tripped in 180 s. And all bands shared one count, each judged by its own limit: once the count had passed 2,457, the low voltage band's, one stray far reading tripped it. At 61.61 Hz it tripped after 25.5 s, where it has to stay for 90 s.

**What the guard does now.** Each band keeps its own count of readings in a row: under `low` (`near`), from `high` on (`above`, swell too), aside (`aside`), far out (`far`) and under `least` where the profile pauses (`sag`). A reading that isn't good counts in each band that allows as many readings as its class or more, and starts again each band that allows fewer. It trips the guard if one of the bands that it counts in is full. A good reading starts every band again. `judge` takes the frequency's own window on the mean cycle of the last whole block of 64 half-cycles, and the far window still on each cycle.

**Our calls, and why.**

| Call | Why |
|---|---|
| A band counts the readings of every class allowed no more than it, and starts again at a class allowed more | A run that mixes classes still trips once it is longer than the most that any class in it allows: the band of that class counts every reading of the run (`RunTrips`). A stray reading of a class allowed fewer, in a long run aside, counts in the aside band and touches no narrower band that the run has started again |
| A far reading is allowed `far`, 3, not `near` | It counts in every band of 3 or more, so it ends no run, and a stray one fills nothing but the far band. Before, a far reading was judged by the count that the whole run had built |
| The frequency's own window on the mean, the far window on each cycle | A crossing found a little off makes one half-cycle longer and the next shorter, so the mean of a block holds only its first and last crossings. The far window has 160 ms (350 ms under Hydro-Québec), and a mean of 0.53 s would make it slower |
| 64 half-cycles, from the device file's `control.mean` | 0.07 Hz in one cycle is 0.002 Hz in the mean, against 0.05 Hz between the station's runs and the band's edges. The mean follows the frequency one to two blocks late, 0.53 to 1.07 s, at the start of a run and at its end alike, which is small against the 90 s that a band has to stay |
| A half-cycle enters the block only if it ends with a crossing, follows one, stands over `least`, and its cycle is inside the far window. Otherwise the block starts again, and the last mean holds until the next block is whole | The first build counted the crossings that the program finds when it starts on the wrong side of zero: a block then held one half-cycle too many, its mean came out 1.6 % short, and BC Hydro's `jump-quick` cut off 7.5 % of its healthy runs, steady ones at 60.4 to 60.8 Hz among them. A block of whole cycles inside the far window has its mean inside it too, so the mean can't make a reading far, nor aside where a profile has no band between its windows |
| No time and no count in the code | The counts stay in the device file, each with its note from the limits file's times. The mean's length is `control.mean` there. The twin refuses an odd one |
| Where the settings reach the build | `twin/src/plan.rs` puts `control.mean` into `Settings`, `twin/src/firmware.rs` writes it into the firmware's settings, and `devices/micro-inverter.json` holds it. The firmware's `WHERE` lists the three new counts after its 13 places, and the rig zeroes all five when the five minutes are over (`twin/src/soc.rs`, `Guard::set`) |
| `EachTrips` restated, `Stays` added, the other statements kept | The old `EachTrips` asked a far reading after any run that isn't good to trip it, which is how the guard tripped at 61.61 Hz. Now the run before it holds no class allowed more. `Stays` says the other side: no band trips before its own count, nor any mix of them. `ForgivesShort` still asks the near limit not to be shorter, which no longer matters; it is kept as it was |

**What is proved, and what is only tested.** Proved for any profile's `Limits`: `take` is `next`, `judge` is `class_of`, and the thirteen promises above, `Stays` among them. Together `RunTrips` and `Stays` say that each band trips after one reading more than its count, and not before, in readings, for any mix; `EachTrips` says the first band by band. The trial in `trials/seven.rs` finds that, at small limits and seen from outside, no copy of the guard with one wrong step keeps the twelve that it asks. `PauseEnds` is about `judge`, which the trial leaves out. Not proved: that a count in readings is the table's time, for a reading is a half-cycle and its length goes with the frequency; that the mean is right; and that a block holds whole cycles. The device file's notes give each count's time at the band's edges, and the stations test them. `wave.rt`'s contracts cover the new code as they cover the rest: no panic, no overflow, off while the guard has tripped.

**What the stations say.** Before is this branch's base, 5d7c087, and after is with this change, on 21 December, each built here. Twin results, not measurements. The short `trip` on the chip's model:

| Profile | Before | After |
|---|---|---|
| BC Hydro | Pass. Longest of 5,304 islands 101.4 ms of 160. 0 of 300 bad mains go on too long, 0 of 500 healthy runs cut off | Pass. 63.9 ms. 0 of 300, 0 of 500 |
| Hydro-Québec | Fail. 1,581.6 ms of 2,000. 2 of 214 bad mains go on too long: the two runs over 61.5 Hz never trip. 4 of 516 healthy runs cut off | Fail. 1,586.7 ms. 0 of 214: the runs over 61.5 Hz trip after 122 s. Still 4 of 516 cut off, 0.78 % of the 0.5 % allowed: 2 runs with notches, 4.5 ms, as under FortisAlberta and Hydro One, and 2 runs held as long as the tables ask, which the question for an island cuts off (below) |
| FortisAlberta | Pass. 80.4 ms. 0 of 214, 2 of 500 | Pass. 89.0 ms. 0 of 214, 2 of 500 |
| Hydro One | Pass. 95.2 ms. 0 of 259, 2 of 500 | Pass. 91.5 ms. 0 of 259, 2 of 500 |

The chip ran every tick as the code beside it under all four. Each group of runs other than the islands and Hydro-Québec's band gives the same count of wrong runs before and after; the islands' times move by a few milliseconds both ways, for the firmware is 272 bytes longer and its ticks fall otherwise. `jump-quick`, without the chip, gives the same output line for line before and after under all four profiles: Hydro-Québec's fails, as before, on 2 of 216 healthy runs, and the other three pass. The `firmware` station passes: the longest tick goes from 24.76 to 26.78 us, of 35, and the flash from 12,904 to 13,176 bytes.

The other way round, the short `trip` without the chip and `jump-quick` on the chip's model give the same verdicts and the same counts of wrong runs before and after under all four profiles. Without the chip, BC Hydro's `trip-quick` is the same line for line, and passes at 60.4 ms; FortisAlberta's and Hydro One's pass, and only their band between the two windows trips 0.5 to 0.6 s later, one block of the mean; Hydro-Québec's fails before and after on the same 4 of 516 healthy runs, and its band's 4 runs trip in time both ways, for the compiled code reads each cycle where it is. On the chip, `jump-quick` passes under BC Hydro, FortisAlberta and Hydro One, and fails under Hydro-Québec on 2 of 216 healthy runs, 0.93 %, before and after; its figures move by a few hundredths of a millisecond, as the ticks fall otherwise.

After `whole-bench` was merged in, at 24f22a6, the twin and the firmware were built again. The firmware is the same, byte for byte. The short `trip` and `jump-quick` without the chip give the same output line for line under all four profiles, and so does Hydro-Québec's short `trip` on the chip. `tests/control.py` refuses the 8 faults of this change there too. A second merge, at 30eb265, changed nothing under `control/`, `twin/` or `firmware/`: the twin was the same, byte for byte, and BC Hydro's short `trip` and Hydro-Québec's `jump-quick` the same, line for line. So the figures here hold for the merged tree.

**The full stations, on 21 December.** The full `trip` is on the chip's model; the full `jump` is without it, as in the full run.

| Station | Before | After |
|---|---|---|
| `trip`, BC Hydro | Pass. Longest of 15,232 islands 76.0 ms of 160. 0 of 3,000 bad mains go on too long, 3 of 5,000 healthy runs cut off (the full run at 49ec1ff, whose control code is the base's) | Pass. 68.1 ms. 0 of 3,000, 3 of 5,000 |
| `trip`, Hydro-Québec | Fail. 1,589.8 ms of 2,000. 2 of 2,120 bad mains go on too long: 2 of the 20 runs between the two windows. 17 of 5,080 healthy runs cut off: 6 with notches, and 11 of the 80 held as long as the tables ask, one of them after 34.3 s, where it has to stay for 90 s | Pass. 1,593.2 ms of 2,000. 0 of 2,120 bad mains: the 20 runs between the two windows all trip, the longest after 122.9 s. 18 of 5,080 healthy runs cut off, 0.35 % of the 0.5 % allowed: 8 with notches, and 10 of the 80 held as long as the tables ask, each within 44 ms, the question for an island again |
| `jump`, BC Hydro | Pass. 7.69 ms after a jump to 137 %. 0.1 % of healthy runs cut off. The blades under 34 V within 44.9, 45.1 and 45.5 ms (the full run at 49ec1ff) | Pass. 7.69 ms. 0.1 %. 44.92, 45.14 and 45.53 ms |
| `jump`, Hydro-Québec | Pass. 8.53 ms. 2 of 1,016 healthy runs cut off, 0.2 %. 44.5, 44.6 and 44.9 ms (the same run) | Pass. 8.53 ms. 2 of 1,016. 44.53, 44.6 and 44.94 ms |

Each run took, on this machine with up to four at once: the full `trip` on the chip 3,411 s under BC Hydro and 5,832 s under Hydro-Québec (5,807 s before); the full `jump` 379 s and 607 s; the short `trip` on the chip 614 to 1,068 s; `jump-quick` 55 to 115 s.

**The planted faults, run on 21 December.** `tests/control.py` ran all 45 cases on this branch, under BC Hydro's profile. It refused 28 of 39 faults and passed all 6 sound changes. It refused the 8 faults that are new or rewritten for this change: the six above by the build of `//control`, and the two in the mean by `relay-quick`. With the mean of a block taken as a half-cycle, 0 % of sound inverters start, of 100 % asked. With a block that keeps cycles out of the far window, 83.75 % start. `relay-quick` also refuses a far reading allowed as many as one under `low`: both contacts open 9 s after the power ends, of 0.1 s allowed.

The other 11 faults get past. They get past the branch's base, 5d7c087, in the same way, so they are older gaps and this change did not make them: the jump check that looks at one half of the cycle only; power that comes back before a half-cycle was good; power that goes on after a half-cycle with no crossing; a second time over the second bound that does not stop it; a tracker that does not fold back when the sun goes; no try after the voltage rises; the current that does not fall with the voltage; cycles that stay longer during a question that never count; cycles that stay longer held against the last cycle alone; the answer to a question that never counts; each side held against the other one. The code as it is passes every short station, so the rule that refuses a known failure made worse by a quarter has nothing to work on.

A ninth fault judges the frequency's own window on the last cycle alone, with each band's own count kept: `judge(&set.limits, cycle, 0, square, crossed)` in `wave.rt`. It is not in `tests/control-faults.json`, for only Hydro-Québec's profile has a band between its windows, and the stations of `tests/control.py` run BC Hydro's. We ran it by hand in Hydro-Québec's short `trip`. Without the chip it passes the band: its 4 runs all trip, the longest after 121.8 s, for the compiled code reads each cycle where it is. On the chip's model it is refused: 1 of 214 bad mains goes on too long, of the band's 4 runs. So with a count per band alone, one of the band's runs still goes on too long on the chip, and the mean is what mends it. We didn't look at which run.

**The cut-offs in Hydro-Québec's `jump-quick`, traced.** They are 2 of the 16 runs held as long as the tables ask, in the band from 55.5 to 58.5 Hz. The station jumps the frequency there at once, by 2.9 and 3.7 Hz, and the power ends 36 and 42 ms later. The crossings come late at once, so the program asks whether the mains are there (`drift`, 6 us). The cycles that it measures during the question are longer than those before it, as an island's are, and it stops. We didn't trace which of the question's two tests ends it. With the question left out, `drift` at 6,000 us in a copy of the device file, the same station cuts off none of 216. It is not the guard's count, and this change leaves it as it was, line for line. The same 2 runs are 2 of the 4 healthy runs that the short `trip` cuts off. A slide of 3 Hz a second makes the cycles 42 us longer in the six half-cycles of the question, which the program rides through; a jump of 3 Hz makes them about 880 us longer at once. Whether a unit has to ride through a jump of the frequency, or only a slide as fast as the class asks, is a question for PLUGS, in gap 28. If it has to, the question could measure the cycles before it after the jump, not before.


## A pause and a pulled plug

Under Hydro-Québec's profile the guard pauses under 51 % of the voltage: no power, the relays closed, the inverter ready to go on. A pulled plug looked like such a sag. The filter's charge stayed on the blades with the relays closed, over 34 V for 654 to 781 ms, where 100 ms is allowed (H11).

**David's call, for PLUGS.** A pause is for a grid that is there and weak. A grid that is there gives crossings of zero, or reads near nothing. So when no crossing comes for longer than a half-cycle and a margin, and the voltage stays over the touch limit, it isn't the grid, and the guard trips, which opens the relays. The ride-through holds for sags where the crossings come, and for a grid held near zero.

**How the code does it.** `wave.rt` already ends a reading after 11 ms with no crossing (`late`, a half-cycle of 8.3 ms and a margin). It now tells `judge` whether the mains crossed zero. With no crossing, and the reading's mean square at the touch limit's or over, `judge` gives far out. `far + 1` such readings trip the guard: 4 readings, 44 ms. The touch limit is the rules' `touch_voltage`, 34 V, read by the twin as the unplug test reads it, and put into each profile's `Limits` as its square in the converter's steps. A device file without it has 0 there, so that every reading with no crossing is far out. `PauseEnds` proves the rule over any profile.

The blades after a pulled plug, `jump-quick`, with sound relays, the line's contact welded and the neutral's welded. Before is the tree without this rule, after is with it, on 21 December, on the tree before the limits left the device file and again after. Both trees give the same figures. Twin results, not measurements:

| Profile | Before | After |
|---|---|---|
| BC Hydro | 43.1, 43.5 and 44.9 ms | The same |
| Hydro-Québec | 512.3, 767.4 and 670.4 ms: fail | 43.2, 44.9 and 45.5 ms: pass |
| FortisAlberta | 43.1, 43.5 and 44.9 ms | The same |
| Hydro One | 43.1, 43.5 and 44.9 ms | The same |

`relay-quick` gives the same figures before and after under all four profiles. The short `trip` on the chip's model keeps its verdict under BC Hydro, Hydro-Québec and FortisAlberta: Hydro-Québec's still fails on its band from 61.5 to 61.7 Hz, with 2 of 214 bad mains and 3 of 516 healthy runs, as before, and its longest island is 1,659.8 ms against 1,663.7. Under Hydro One, on the earlier tree, it went from 1 healthy run of 500 cut off to 3, where 0.5 % is allowed, so from pass to fail. On the later tree it went from 1 to 2, and passes. Without the chip, on the later tree, Hydro One's short `trip` gives the same output line for line with and without the rule. On the chip's model, a firmware with the same code and the touch limit set out of reach, at 10,000 V, gives the same output line for line as the firmware with the rule: 2 healthy runs of 500 cut off, and 1 on the tree without the rule. So the rule changes nothing that the code decides there. The firmware with the rule is 96 to 104 bytes longer, its ticks fall otherwise, and that moves single runs both ways: BC Hydro's longest island went from 98.7 to 96.1 ms, FortisAlberta's from 96.2 to 80.7.

Under Hydro-Québec a pulled plug still leaves the relays closed for up to 1.65 s in some runs. In those the blades are under 34 V within 46 ms all the same, so the readings with no crossing stand under the touch limit, and the guard rides through as for a grid held near zero, until the sag count runs out. Why the blades fall that fast in those runs, with the relays closed, the twin doesn't say.

The full stations on the later tree, with the rule, against the full run kept before it:

| Station | Before | After |
|---|---|---|
| `jump`, BC Hydro | Pass. The blades under 34 V after 44.9, 45.1 and 45.5 ms | The same, line for line |
| `jump`, Hydro-Québec | Fail. The blades under 34 V after 750.6, 653.8 and 780.9 ms. 0 of 1,016 healthy runs cut off | Pass. 44.5, 44.6 and 44.9 ms. 2 of 1,016 healthy runs cut off, 0.2 % of the 0.5 % allowed |
| `trip`, BC Hydro, on the chip | Pass. The longest of 15,232 islands 76.6 ms, 3 of 5,000 healthy runs cut off | Pass. 74.5 ms, 3 of 5,000 |
| `trip`, Hydro-Québec, on the chip | No full run was kept. The short one failed: 1,663.7 ms, 2 of 214 bad mains and 3 of 516 healthy runs | Fail, on the same band from 61.5 to 61.7 Hz: 1,608.1 ms, 2 of 2,120 bad mains go on too long, 17 of 5,080 healthy runs cut off (0.33 % of the 0.5 % allowed), and 11 of the 80 runs held as long as the tables ask are cut off |

Without the chip, on the later tree, Hydro-Québec's short `trip` judges every healthy run and every bad mains the same with and without the rule: 4 of 516 healthy runs cut off, 0 of 214 bad mains missed. Its islands move a little. The longest goes from 1,626.8 to 1,644.8 ms, of 2,000, and the mean of the climbing search from 1,452.7 to 1,434.0 ms. A far reading was allowed the near count, 2,457 readings, where a sag reading is allowed 150 (since 21 December it is allowed `far`, 3). So where a reading with no crossing takes the place of the sag reading that would have tripped it, the trip can wait for the next sag reading. We didn't trace which runs moved, or why.

The kept Hydro-Québec `jump` is from before the control code's other changes of 21 December. Without the rule, on the later tree, `jump-quick` cuts off 2 of 216 healthy runs too, so those cut-offs don't come from the rule. They come from the question for an island, as traced in the section on gap 28 above.
