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

Each reading is a half-cycle of the mains, or 11 ms with no crossing of zero. `judge` puts it in one of seven classes: good, low, high, aside (out of the frequency's own window), far, sag and swell. Sag and swell pause where the profile says so. `take` is proved to be `next` of [`specs/Lib.antt`](specs/Lib.antt), and these are proved of `next` for any profile's `Limits`. So each of the four profiles keeps them, and nothing is proved four times.

| Promise | What it says |
|---|---|
| `NeverMisses` | `far + 1` far readings in a row trip it, whatever came before |
| `NeverCriesWolf` | While readings are good, a guard that hasn't tripped doesn't trip |
| `ForgivesShort` | After a good reading, `far` far readings or fewer don't trip it, if the near limit isn't shorter |
| `StaysOff` | From any reading that isn't good, it takes more than `wait` good ones in a row to start again |
| `NeverMissesBand` | One more reading of a class than the profile allows trips it, whatever came before |
| `RidesThrough` | After a good reading, as many readings of a band as the profile allows don't trip it |
| `PausesWhen` | After a reading, it pauses just when the reading's class asks for a pause |
| `RunTrips`, new | A run trips it whatever its mix. Readings that aren't good, of any classes, pauses too, trip it once the run is longer than the most that the profile allows of any class in it, whatever came before |
| `EachTrips`, new | The same, reading by reading. In a run of readings that aren't good, a reading trips it once as many readings of the run stand before it as its own class allows |
| `OnlyGoodRestarts`, new | Nothing but good restarts it. After any reading that isn't good, a pausing one too, a tripped guard stays tripped, and its count of good readings is back at zero |
| `GoodRestarts`, new | `wait + 1` good readings in a row leave it running, from any guard |
| `PauseEnds`, new | A pause never outlasts `far + 1` readings with no crossing of zero while the voltage stands at the touch limit or over. They trip it, whatever came before, and it doesn't pause |

### Why the new ones

On 20 December a trial for PLUGS's research made every copy of a small guard with one step that goes wrong. Of 1,386 copies, 577 kept the four theorems that the guard had then, and 331 of those were unsafe: some readings leave the copy running where the right guard has tripped. Kirchhoff's own guard was right all along, for `take` is proved to be `next`. The promises matter when somebody else writes a guard and we have to judge it.

The guard has seven classes and a pause now. The same trial on `next` as it is now, with seven readings, and the outside seeing whether it has tripped and whether it pauses. The trial is [`trials/seven.rs`](trials/seven.rs): `bazel run //control/trials:seven`, with six limits after `--` (far, near, above, aside, sag and wait), or none for the three sets below. Each step of its machines is the guard's own `Guard::take`, which is proved to be `next`, so it counts the guard itself. Until 21 December it was `trials/seven.py`, which wrote `next` again in Python; on that day both printed the same table, byte for byte, at its three sets and at twelve others. At the limits far 3, near 6, above 4, aside 8, sag 2 and wait 5, the smallest machine has 29 states, and 5,684 copies have one wrong step:

| A copy has to keep | Copies that do | Unsafe ones of those |
|---|---|---|
| The trial's four theorems | 3,825 | 2,518 |
| The seven theorems before these | 1,569 | 1,030 |
| The seven, and `RunTrips` | 934 | 395 |
| The seven, and `OnlyGoodRestarts` | 1,131 | 592 |
| The seven, `RunTrips` and `OnlyGoodRestarts` | 569 | 30 |
| The seven, `RunTrips` and `EachTrips` | 904 | 365 |
| The seven, `RunTrips`, `EachTrips` and `OnlyGoodRestarts` | 539 | 0 |
| All of them, `GoodRestarts` too | 517 | 0 |

At two smaller sets of limits the unsafe ones go from 163 and 156, past 4 and 2 with `RunTrips` and `OnlyGoodRestarts`, to 0 with `EachTrips` too. These are counts at small limits, not at a profile's.

**How we read the trial's wording with seven classes.** The trial asked that "near or far readings in a row trip it". With seven classes, all of them share one count, and each judges it by its own limit. So we read it as `RunTrips`: a run longer than the largest count that any class in it allows. That is what was asked, and it leaves 30 unsafe copies above. They skip one class's own limit once, and still trip within the run's largest count. `EachTrips` asks each reading to keep its own class's limit, and then none is left. Both are proved, and `RunTrips` follows from the same steps. A far reading counts against `near` in a mix, as `allowed` says. `far` bounds a run of far readings alone, which `NeverMisses` says: any other class starts the far count again, so in a mix `far` bounds nothing. With far 3, sag 5 and near 190, the run far, far, sag, far, far, far is longer than 5, and neither count is full.

### Two faults that keep `take ≡ next`

[`tests/control.py`](../tests/control.py) plants faults in the code and looks whether a proof or a station refuses each. Two of them now change the specification's `next` and `guard.rt` alike, so that the code still keeps its contract. Only the promises can refuse them. No profile that the stations run there pauses, so no station sees them.

| Fault | Build of `//control` | Old theorems |
|---|---|---|
| A pausing reading starts a tripped guard again | Fails in `step_stays`, the step of `OnlyGoodRestarts`: a sag reading leaves a tripped guard running | All seven hold. Checked over every guard in four boxes of small limits by `faults.py`, beside `seven.py` |
| A pause begins the count of readings anew | Fails in `step_counts`, the step of `RunTrips` and `EachTrips`: low and sag readings by turns never trip it. It also fails in `band_counts`, the step that `NeverMissesBand`'s proof takes through the guard's own count. That step says more than `NeverMissesBand`, which still holds | All seven hold, by the same check |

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

Without the chip, on the later tree, Hydro-Québec's short `trip` judges every healthy run and every bad mains the same with and without the rule: 4 of 516 healthy runs cut off, 0 of 214 bad mains missed. Its islands move a little. The longest goes from 1,626.8 to 1,644.8 ms, of 2,000, and the mean of the climbing search from 1,452.7 to 1,434.0 ms. A far reading is allowed the near count, 2,457 readings, where a sag reading is allowed 150. So where a reading with no crossing takes the place of the sag reading that would have tripped it, the trip can wait for the next sag reading. We didn't trace which runs moved, or why.

The kept Hydro-Québec `jump` is from before the control code's other changes of 21 December. Without the rule, on the later tree, `jump-quick` cuts off 2 of 216 healthy runs too, so those cut-offs don't come from the rule.
