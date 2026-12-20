# What a real device's parts change in the control

The micro-inverter of 19 December had no relays at the mains, no tracker for the panel, no slow start and no fast stop. This page says what each of them does now, with figures from before and after. Nothing here was built or measured. All of it is a model. [`control.json`](control.json) has every figure with its draws and seeds.

Before is the program of 19 December in today's test rig. After is the program of this branch. Both see the same draws. Only independent draws give a rate. A search that climbs towards long islands gives a worst case and no rate.

## In short

| Step | What | Before | After | Limit |
|---|---|---|---|---|
| 1 | Islands, the short search with the compiled code | 148 ms at worst | 120.8 ms at worst | 160 ms |
| 1 | The same with the real program on the chip's model | 102 ms | 119 ms | 160 ms |
| 2 | Both contacts open after a trip | there were none | 4.9 ms | 100 ms |
| 2 | Contacts meet this far from a crossing of the mains | there were none | 0.83 ms | 1.2 ms |
| 2 | Welded or dead contacts caught before the start | there were none | 100 % | 100 % |
| 3 | Greatest rise of the power in one second | 104 % of rated | 2.69 % | 20 % |
| 4 | Power gone after a jump to 137 % | 37.3 ms | 9.2 ms | 17 ms |
| 5 | Share of the panel's best, mean of five lights | 49.8 % | 100.1 % | 99 % |
| 6 | Islands with two inverters | 87.8 ms | 64.4 ms | 160 ms |
| 6 | **Islands with a motor in the house** | 1,489 ms, 56 % too long | **387 ms, 1.8 % too long** | 160 ms |
| 7 | Direct current in the output | 14.1 mA, 0.68 % | 0.8 mA, 0.04 % | 0.5 %, and 5 mA in the United Kingdom |
| 7 | Distortion at full power | 27.1 % | 3.9 % | 5 % |
| 7 | Blades under 34 V after the plug is pulled | 164 ms | 42.7 ms | 100 ms |

One room fails: `house`, because of the motor.

## 1. The rig knows the bias and the relays

The two pins that read the mains rest at half the supply, a little apart from each other. The rig has that now, and the two contacts in the wires, each with its own time. The program learns the resting points. Without the bias, 0 of 80 inverters start. It reads no mains then, and stays off.

All rooms of 19 December pass again, but see "What fails".

## 2. The program drives the relays

After the wait, the program closes one contact alone, looks at the link, opens it, and does the same with the other one. If the link fills through one contact, the other one is welded. If it doesn't fill with both, one is dead. In each case the program stays off and the lamp says so. 100 of 100 were caught in each of the five cases.

In the same check the program times each contact. It has to: the relay's sheet gives 15 ms at most and no least time. A contact that takes 9 ms and is taken for 15 would meet the mains 6 ms off, near the peak. With the time that it learnt, the contacts meet 0.83 ms from a crossing at most. That holds if one relay repeats its own time within 0.4 ms. This is our guess, and the sheet says nothing. At 0.6 ms it would be about 1.23 ms, just over our own limit of 1.2.

The relay changed on the way, from one of 10 ms to one of 15 ms. The whole weld check takes longer for it. Nothing else changed.

If the program hangs, both coils are off within 4.3 ms. If the crystal stops, 0.02 ms. If a bit of the flash flips, it takes up to 198 ms, because the program reads its whole flash in rounds. The contacts open up to 5 ms after that, by the sheet. The diodes at the coils make a relay let go later, and the sheet doesn't say how much.

The trip guard's proof stands, and `control/specs` is as it was.

## 3. The slow start

The power rises over 300 s in a straight line. After each trip it starts again from zero.

## 4. The fast stop

The program looks at each reading. After 33 high ones in a row, which is 1.7 ms, it stops. High is above 120 % of the mains' usual peak, or a link above its limit.

When the plug is pulled under power, the voltage at the blades jumps, and this check sees it. The power stage stops after 4 to 8 ms on the mean and 36.6 ms at most, from 10 to 100 % of the power. A room that takes 17 ms as the longest is wrong: in a few cases, where the pull comes near a crossing and the load of the filter holds the voltage, only the slower check for an island sees it. The blades are under 34 V after 42.7 ms at most, with sound relays and with either one welded.

Of 1,000 healthy mains, the inverter left 1 time. Before, it left 0 or 1.

## 5. The tracker

| Light | Before | After |
|---|---|---|
| 100 % light | 94.8 % | 101.9 % |
| 75 % light | 48.2 % | 99.4 % |
| 50 % light | 47.8 % | 99.7 % |
| 25 % light | 41.2 % | 99.8 % |
| 10 % light | 17.2 % | 99.8 % |
| A cloud, 10 % of full light a second | 47.8 % | 99.5 % |
| A cloud, 30 % of full light a second | 48 % | 98.8 % |
| A cloud, 100 % of full light a second | 53.9 % | 99.2 % |

It moves the panel's voltage by 0.4 V and looks which way gives more. If the light goes, it folds back before the panel's voltage breaks down. When nine tenths of the light go at once, none of the inverters leaves the mains.

More than 100 % at full light isn't a wonder: the panel gives more than the inverter's rated power, so the rated power is the best there, and the current's own error is in the figure.

The steps of the tracker don't help an island. The longest island with the tracker is no longer than without it, and the distortion at full power is 3.5 % with its steps and 3.5 % without them, on the mean.

## 6. Harder houses

Two inverters in one house push the frequency the same way, so they find an island as one does. Their phases aren't tied.

A motor is harder. Its rotor turns on and holds the frequency, and the program looks for an island by pushing the frequency. No setting of that push helps. Two things do, and both use the voltage:

- **The current falls faster than the voltage.** If the voltage falls by more than 1 % under its own slow mean, the current falls by 20 times what is past it. The mains don't mind. An island's voltage falls further, and soon it is out of bounds.
- **A try after a rise.** If the voltage rises by more than 3 %, the current is 80 % smaller for six half-cycles. The mains stay as they are. An island falls.

| Program | Longest island with a motor | Longer than 160 ms |
|---|---|---|
| 19 December | 1,489 ms | 1,129 of 2,000 (56 %) |
| With the first of the two | 503 ms | 168 of 2,000 (8.4 %) |
| With both | 387 ms | 35 of 2,000 (1.8 %) |

The motor here takes 90 W at its shaft, and its load is a constant one. What is left are islands in which the motor and the other loads take just what the inverter gives, so the voltage moves by less than 1 %. Our best guess for closing it is a try that comes by itself, every half second or so, in which the current is smaller for two half-cycles. Nobody tried that here. It costs a little power, and two inverters would have to try at the same time.

Standard tests for islands have no motor in them.

### Deep searches

Islands that live longer than so many milliseconds, for each 100,000 independent draws. The last column is the worst that a climbing search found, and says nothing about how often.

| | Draws | 60 | 80 | 100 | 160 | Longest drawn | Longest climbed |
|---|---|---|---|---|---|---|---|
| 19 December, one inverter | 200,000 | 1491 | 65 | 3 | 0 | 119.6 ms | 147.5 ms |
| With the relays and the new board, without the rest | 200,000 | 1469 | 63.5 | 1 | 0 | 104.3 ms | 135.2 ms |

Not finished in time: now, one inverter, now, two inverters, now, an inverter on its ramp, now, a motor in the house.

## 7. The current itself

The room `wave` looks at four loads. It found two faults.

- **Direct current.** With the real program on the chip's model, up to 19.6 mA flowed, which is 0.94 % of the rated current. The limit is 0.5 %. The two pins at the mains have dividers with their own errors, and the chip's converter adds its own. Now the program compares what flowed on each side, with the one amplifier that sees both, and keeps them alike. That leaves 1.3 mA.
- **Distortion at full power.** Some inverters of 19 December asked for more than the panel has, and the link broke down: 27 %. The tracker ends that.

| Load | Distortion before | After | On the chip |
|---|---|---|---|
| 25 % | 1.44 % | 1.32 % | 1.44 % |
| 50 % | 2.45 % | 2.11 % | 2.26 % |
| 75 % | 3.78 % | 3.03 % | 3.22 % |
| 100 % | 27.09 % | 3.85 % | 4 % |

## What fails

- **`house`:** 35 of 2,000 houses with a motor, as above.
- **The tick is nearly full.** With the real program, the longest one takes 34.11 of 35 µs. The limit is our own, and the chip has 50. The relays, the tracker and the voltage checks took 8 µs more than the program of 19 December.
- **One relay's own spread is a guess.** See step 2.
- **The circuit room has not judged the new design here.** Until commit 333a687 its decks left the relays out, so the island in the deck had no path to the house.

## Faults planted in the control code

`tests/control.py` changes one thing in a copy of the control code, tries its proofs, and asks the short rooms without the chip. Of 13 faults, 4 got past. No sound change was tried in time.

| Planted | Refused by |
|---|---|
| a ramp that jumps to full after five seconds | sun-quick |
| the jump check with the wrong sign | relay-quick |
| the jump check looks at one half of the cycle only | **nothing: a miss** |
| the jump check never looks at the link | jump-quick |
| a tracker that runs away from the best point | sun-quick |
| the two sides of the current driven apart | wave-quick |
| the current does not fall with the voltage | **nothing: a miss** |
| no try after the voltage rises | **nothing: a miss** |
| a try that never ends | **nothing: a miss** |
| the contacts stay closed after a trip | jump-quick, proof, relay-quick |
| the check for a welded line contact always says good | relay-quick |
| the check for a welded neutral contact always says good | relay-quick |
| a contact that never closes not noticed | relay-quick |

Not tried in time: the contacts ordered at the crossing, and not before it; no new ramp after a trip; the jump check adds up ticks that are not in a row; a tracker that does not fold back when the sun goes; a tracker that goes over its ceiling; each side held against the other one; the resting points of the two pins taken as equal; the tracker looks the other way first; the program waits a little longer before it aims; a jump counts from a strictly greater voltage; the fold leaves a tenth, and not an eighth.


## What is still not modelled

- Contacts that bounce. The relay's sheet says nothing about it.
- What the diodes at the coils do to the time of release.
- Shade on a part of the panel, which gives a curve with two tops.
- More than two inverters, or two that run different programs.
- More than one kind of motor. Its figures are a textbook's, from memory, and weren't checked against the book.
- The lamp. The program gives the order, and nothing looks at it.

## What changed in the device file

New keys stand in `control`, `rules` and `tolerance`, and there is a new section `house` for the motor. Outside of these: `sense.link_top`, `sense.link_bottom` and `sense.panel_hold`, the varistor's model, and the sources of the new figures. No part, net, land or level changed here. `relay_close` and `relay_open` are margins over the longest times in the relay's own sheet, and not the times themselves.
