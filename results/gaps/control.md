# What a real device's parts change in the control

The micro-inverter's first version, in commit 92bdb2f, had no relays at the mains, no tracker for the panel, no slow start and no fast stop. This page says what each of them does now, with figures from before and after. Nothing here was built or measured. All of it is a model. [`control.json`](control.json) has every figure with its draws and seeds.

Before is the first version's program in today's test rig. After is the program of this branch. Both see the same draws. Only independent draws give a rate. A search that climbs towards long islands gives a worst case and no rate, and two such searches can differ by 20 ms by luck.

## In short

| Step | What | Before | After | Limit |
|---|---|---|---|---|
| 1 | Islands, the short search with the compiled code | 148 ms at worst | 120.8 ms at worst | 160 ms |
| 1 | The same with the real program on the chip's model | 102 ms, in its full search | 119 ms | 160 ms |
| 1 | Healthy mains that cut the inverter off, full search | 5 of 5,000 compiled, 3 with the real program | 5 of 5,000 compiled | 25 of 5,000 |
| 2 | Both contacts open after a trip | there were none | 4.9 ms | 100 ms |
| 2 | Contacts meet this far from a crossing of the mains | there were none | 0.83 ms | 1.2 ms |
| 2 | Welded or dead contacts caught before the start | there were none | 100 % | 100 % |
| 3 | Greatest rise of the power in one second | 104 % of rated | 2.69 % | 20 % |
| 4 | Power gone after a jump to 137 % | 37.3 ms | 9.2 ms | 17 ms |
| 5 | Share of the panel's best, mean of five lights | 49.8 % | 100.1 % | 99 % |
| 6 | Islands with two inverters | 87.8 ms | 64.4 ms | 160 ms |
| 6 | **Islands with a motor in the house** | 1,489 ms, 56 % too long | **387 ms, 1.8 % too long. A deeper search: 747 ms, 2.4 %** | 160 ms |
| 7 | Direct current in the output | 14.1 mA, 0.68 % | 0.8 mA, 0.04 % | 0.5 %, and 5 mA in the United Kingdom |
| 7 | Distortion at full power | 27.1 % | 3.9 % | 5 % |
| 7 | Blades under 34 V after the plug is pulled | 164 ms | 42.7 ms | 100 ms |

One station fails: `house`, because of the motor.

## 1. The rig knows the bias and the relays

The two pins that read the mains rest at half the supply, a little apart from each other. The rig has that now, and the two contacts in the wires, each with its own time. The program learns the resting points. Without the bias, 0 of 80 inverters start. It reads no mains then, and stays off.

The first version's stations `schematic`, `firmware` and the short `trip` pass again, the last two with the real program. The full `trip` passes with the compiled code. With the real program it wasn't run here on the final code, and neither were `circuit`, `board`, `factory` and `heat`.

## 2. The program drives the relays

After the wait, the program closes one contact alone, looks at the link, opens it, and does the same with the other one. If the link fills through one contact, the other one is welded. If it doesn't fill with both, one is dead. In each case the program stays off and the lamp says so. 100 of 100 were caught in each of the five cases.

In the same check the program times each contact. It has to: the relay's sheet gives 15 ms at most and no least time. A contact that takes 9 ms and is taken for 15 would meet the mains 6 ms off, near the peak. With the time that it learnt, the contacts meet 0.83 ms from a crossing at most. That holds if one relay repeats its own time within 0.4 ms. This is our guess, and the sheet says nothing. At 0.6 ms it would be about 1.23 ms, just over our own limit of 1.2.

The relay changed on the way, from one of 10 ms to one of 15 ms. The whole weld check takes longer for it. Nothing else changed.

If the program hangs, both coils are off within 4.3 ms. If the crystal stops, 0.02 ms. If a bit of the flash flips, it took 196 ms, because the program reads its whole flash in rounds. The contacts open up to 5 ms after that, by the sheet. The diodes at the coils make a relay let go later, and the sheet doesn't say how much.

The trip guard's proof stands, and `control/specs` is as it was.

## 3. The slow start

The power rises over 300 s in a straight line. After each trip it starts again from zero.

## 4. The fast stop

The program looks at each reading. After 33 high ones in a row, which is 1.7 ms, it stops. High is above 120 % of the mains' usual peak, or a link above its limit.

When the plug is pulled under power, the voltage at the blades jumps, and this check sees it. The power stage stops after 4 to 8 ms on the mean and 36.6 ms at most, from 10 to 100 % of the power. So 17 ms isn't the longest, and a station mustn't take it for that. The slowest ones look like pulls that the fast check doesn't see, and that the slower check for an island ends. We didn't count them. The blades are under 34 V after 42.7 ms at most, with sound relays and with either one welded.

Of 1,000 healthy mains, the inverter left 1 time. Before, it was 0 of 1,000. In the full `trip` station it was 5 of 5,000. The first version had 5 of 5,000 there with the compiled code and 3 of 5,000 with the real program. Such differences are small enough to be luck. All 5 had notches and ringing on the mains.

A small and lasting rise of the mains, by 3 to 6 %, sets off a try (see step 6). Two seconds later the power is back, to 98 % at least in 50 runs.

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

The steps of the tracker don't help an island. With its steps the longest of 300 islands lived 57.9 ms, and without them 58.2 ms. The distortion at full power is 3.6 % with them and 3.5 % without, on the mean.

## 6. Harder houses

Two inverters with the same program in one house let go as fast as one does.

A motor is harder. Its rotor turns on and holds the frequency, and the program looks for an island by pushing the frequency. No setting of that push that we tried helps. Two things do, and both use the voltage:

- **The current falls faster than the voltage.** If the voltage falls by more than 1 % under its own slow mean, the current falls by 20 times what is past it. The mains don't mind. An island's voltage falls further, and soon it is out of bounds.
- **A try after a rise.** If the voltage rises by more than 3 %, the current is 80 % smaller for six half-cycles. The mains stay as they are. An island falls.

| Program | Longest island with a motor | Longer than 160 ms |
|---|---|---|
| First version | 1,489 ms | 1,129 of 2,000 (56 %) |
| With the first of the two | 503 ms | 168 of 2,000 (8.4 %) |
| With both | 387 ms | 35 of 2,000 (1.8 %) |

The deep search below drew 4,000 more: 95 were longer than 160 ms, so about 2 % is the better figure. Where it climbed towards long ones, it found one of 747 ms. The same search on the first version found one that never let go.

The motor here takes 90 W at its shaft, and its load is a constant one. What is left are islands in which the motor and the other loads take just what the inverter gives, so the voltage hardly moves. In the longest one of the station `house` it stayed within 2 % for 330 ms. Our best guess for closing it is a try that comes by itself, every half second or so, in which the current is smaller for two half-cycles. Nobody tried that here. It costs a little power, and two inverters would have to try at the same time.

The usual test in North America, that of IEEE 1547.1, has no motor in it.

### Deep searches

Islands that live longer than so many milliseconds, for each 100,000 independent draws. The last column is the worst that a climbing search found, and says nothing about how often.

| | Draws | 60 | 80 | 100 | 160 | Longest drawn | Longest climbed |
|---|---|---|---|---|---|---|---|
| First version, one inverter | 200,000 | 1491 | 65 | 3 | 0 | 119.6 ms | 147.5 ms |
| With the relays and the new board, without the rest | 200,000 | 1469 | 63.5 | 1 | 0 | 104.3 ms | 135.2 ms |
| Now, one inverter | 100,000 | 269 | 1 | 0 | 0 | 92.1 ms | 107.5 ms |
| Now, two inverters | 8,000 | 575 | 0 | 0 | 0 | 72.4 ms | 111.3 ms |
| Now, an inverter on its ramp | 8,000 | 50 | 0 | 0 | 0 | 63.2 ms | 83.6 ms |
| First version, a motor in the house | 4,000 | 93400 | 84625 | 75300 | 56550 | 1645.5 ms | never let go |
| Now, a motor in the house | 4,000 | 49500 | 19475 | 9500 | 2375 | 348.9 ms | 747.2 ms |

## 7. The current itself

The station `wave` looks at four loads. It found two faults.

- **Direct current.** With the real program on the chip's model, and before this was mended, up to 19.6 mA flowed, which is 0.94 % of the rated current. The limit is 0.5 %. The two pins at the mains have dividers with their own errors, and the chip's converter adds its own. Now the program compares what flowed on each side, with the one amplifier that sees both, and keeps them alike. That leaves 1.3 mA.
- **Distortion at full power.** Some inverters of the first version asked for more than the panel has, and the link broke down: 27 %. The tracker ends that.

| Load | Distortion before | After | On the chip |
|---|---|---|---|
| 25 % | 1.44 % | 1.32 % | 1.44 % |
| 50 % | 2.45 % | 2.11 % | 2.26 % |
| 75 % | 3.78 % | 3.03 % | 3.22 % |
| 100 % | 27.09 % | 3.85 % | 4 % |

## What fails

- **`house`:** 35 of 2,000 houses with a motor, as above.
- **The tick is nearly full.** With the real program, the longest one takes 34.11 of 35 µs. The limit is our own, and the chip has 50. The relays, the tracker and the voltage checks took 8 µs more than the first version's program.
- **One relay's own spread is a guess.** See step 2.
- **The circuit check has not judged the new design here.** Until commit 333a687 its decks left the relays out, so the island in the deck had no path to the house.

## Faults planted in the control code

`tests/control.py` changes one thing in a copy of the control code, tries its proofs, and asks the short stations without the chip. Of 20 faults, 4 got past. Of 2 sound changes, 0 were refused.

| Planted | Refused by |
|---|---|
| the current does not fall with the voltage | house-quick |
| no try after the voltage rises | **nothing: a miss** |
| a try that never ends | jump-quick |
| the contacts ordered at the crossing, and not before it | relay-quick |
| no new ramp after a trip | relay-quick |
| the jump check adds up ticks that are not in a row | proof |
| a tracker that does not fold back when the sun goes | **nothing: a miss** |
| a tracker that goes over its ceiling | proof, sun-quick |
| the resting points of the two pins taken as equal | relay-quick |
| a ramp that jumps to full after five seconds | sun-quick |
| the jump check with the wrong sign | relay-quick |
| the jump check looks at one half of the cycle only | **nothing: a miss** |
| the jump check never looks at the link | jump-quick |
| a tracker that runs away from the best point | sun-quick |
| the two sides of the current driven apart | wave-quick |
| each side held against the other one | **nothing: a miss** |
| Sound: the tracker looks the other way first | nothing, as it should |
| Sound: the program waits a little longer before it aims | nothing, as it should |
| the contacts stay closed after a trip | jump-quick, proof, relay-quick |
| the check for a welded line contact always says good | relay-quick |
| the check for a welded neutral contact always says good | relay-quick |
| a contact that never closes not noticed | relay-quick |

Not tried in time: a jump counts from a strictly greater voltage; the fold leaves a tenth, and not an eighth.

At first 6 of the 20 got past. Two of these were mended, and the table shows them after that. What they mean:

- **The jump check that looks at one half of the cycle** still stops within the 17 ms that the rule gives, so no station has a reason to refuse it. It is slower.
- **No fall with the voltage (mended), and no try after a rise (still a miss):** both make the motor's islands longer, and the station `house` fails because of a motor already. The script now also refuses a known failure that gets worse by a quarter. That catches the first one: 953 ms and not 413. Without the try, the longest island in the short station grows by less than that.
- **A try that never ends (mended)** leaves the power at about a quarter after the mains rise a little. No station looked at that. The station `jump` does now, and refuses it.
- **Each side held against the other one** should do its harm on the chip, where the two pins' errors are larger. These stations run without the chip, and we didn't try it there. An earlier state with one mean for both sides had 5.91 % of distortion on the chip, over the limit, and 3.8 % without it.
- **A tracker that doesn't fold back** stayed on and took enough in the short station `sun`. So the stations don't show what the fold is good for. With it, the panel's lowest voltage was 23.8 V when nine tenths of the light went at once. No station sets a limit for that voltage.

## What is still not modelled

- Contacts that bounce. The relay's sheet says nothing about it.
- What the diodes at the coils do to the time of release.
- Shade on a part of the panel, which gives a curve with two tops.
- More than two inverters, or two that run different programs.
- More than one kind of motor. Its figures are a textbook's, from memory, and weren't checked against the book.
- The lamp. The program gives the order, and nothing looks at it.

## What changed in the device file

New keys stand in `control`, `rules` and `tolerance`, and there is a new section `house` for the motor. Outside of these: `sense.link_top`, `sense.link_bottom` and `sense.panel_hold`, the varistor's model, and the sources of the new figures. No part, net, land or level changed here. `relay_close` and `relay_open` are margins over the longest times in the relay's own sheet, and not the times themselves.
