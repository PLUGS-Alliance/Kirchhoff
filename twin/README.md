# The twin

The twin carries one device file through a row of stations. Each station reads the same file, in the same units, and ends in a pass or a fail. The test subject is a 250 W, 120 V plug-in micro-inverter for one solar panel, in [`devices/micro-inverter.json`](../devices/micro-inverter.json): 131 parts, 80 nets and 38 kinds of part.

The last question is one rule. If the mains go away, the inverter has to stop. BC Hydro's technical interconnection requirements for generators up to 100 kW (DGTIR-100, Rev 3, clause 4.1.9.3) allow 0.16 seconds. They don't say how to test it, so the test here is ours.

**Don't build it and don't order the board.** Nothing here was built or measured, and no qualified person has reviewed it.

## The stations

| Station | What it asks | Who answers |
|---|---|---|
| `schematic` | Is everything wired, insulated, and inside its voltage limits? | The proved `circuit` crate |
| `firmware` | Does the real program start, wait its five minutes, keep its time and fail safe? | The program's own bytes, on a model of the chip |
| `trip` | Does the inverter let go in time in every island that we can find, and hold on when the mains are healthy? | The same program on the same chip, against a model of the house in Rattle |
| `relay` | Does a sound inverter start, is a welded or a dead contact caught first, do the contacts meet near a crossing of the mains, and are they open soon after a trip? | The control code against the same model of the house |
| `jump` | Is the power gone within 17 ms of a voltage jump, are the blades safe soon after the plug is pulled, and how high does the voltage go in the house, and for how long, when the mains go and little load stays? | The same. The limits for the house are IEEE 1547's, as a talk quotes them |
| `sun` | Does it take what the panel can give, in any light and under clouds, and does it start slowly? | The same, with a panel that follows the light |
| `house` | Does it let go with a second inverter, or with one of four kinds of motor in the house? | The same |
| `wave` | Is the current clean from a quarter load to full, and how much direct current is in it? | The same |
| `circuit` | Do the real part values do what the other stations took as given? | ngspice, outside the stack. The station checks its answers |
| `board` | Can it be placed and routed with every distance, width and joint? | A search finds a board. The proved `board` crate takes it or refuses it |
| `factory` | Do the Gerber, drill, parts and placement files say the same board? | The station reads its own files back and measures them |
| `heat` | Is each part below its ceiling, in still air at 50 °C? | The station solves the heat. The proved `circuit` crate judges the answer |

The control code in `control/` is whole numbers alone, and the chip runs it 20,000 times a second. [`firmware/`](../firmware/README.md) puts it into a real program for an STM32G431, and [`chip/`](../chip/README.md) is our model of that chip. At each tick Rattle's own build of the control code runs beside the chip on the same readings, and one different order is a fail. Its trip guard is proved: after so many far readings in a row it has tripped, whatever came before, and while the readings are good it doesn't trip. A run of readings that aren't good, pauses too, trips it once the run outlasts what each class allows, each band keeps its own count and doesn't trip before it is full, nothing but good readings starts it again, and a pause ends when no crossing comes while the blades hold a voltage that may not be touched. [`control/`](../control/README.md) lists the promises.

## A device with no power stage

The class file names the rig (`classes/CLASS.json`, `rig`), and the composer writes it into the device file. The stations above are for `flyback-bridge`. A smart plug is a `switched-load`: a fuse, a relay and an outlet. It takes `schematic`, `board` and `factory` as they are, and three more. Every other station that models a power stage refuses it by name, and `load` refuses the inverter.

| Station | What it asks of a switched load |
|---|---|
| `load` | At the rated current, does each part on the way bear it, can the fuse break a short at the outlet, and what passes with the relay open? It finds the way from the plug to the outlet in the design's own paths. It writes what each part loses |
| `relay` | Does a relay open the live line? Does its contact bear the first moment, closed on the crest into an empty capacitor, and its open gap a surge? Is any part joined to the outlet's live pin, without which nothing can tell that the contact has welded? |
| `heat` | The same solver and the same proved check as for the inverter, with the losses from `load`. A box needs no metal blocks. `box.inside_emissivity` lets the board radiate to the case. It is counted at the temperature of the air outside, which is too little and never too much. The inverter's file has no such figure, and its answers haven't changed |

The device file gives `rating`, `mains.resistance`, `load.outlet` (which part is the outlet), `load.rush_ohms` and `box`. A part's type gives its contact, its fuse and their limits. [`tests/second-class/device.json`](../tests/second-class/device.json) is the test subject, with six parts. It fails `relay`, for nothing on its board looks at the outlet, and it fails `heat`, for its fuse gets to 115 °C inside and bears 100. Both are true of that board, which was drawn to try the programs and not to be built.

What these don't say: the tracks' own heat, the heat that the blades and the outlet carry away, what a motor or a lamp draws as it starts, how often the contact can switch, how well the plug measures, and anything about its program.

An inverter with a relay in one line or in none now fails `relay`. Before, the station said "not run" and ended well.

## Units

`units/` is the shared list: 27 quantities, each counted in whole steps, from nanometres and microvolts to picohenries, femtofarads and microkelvins. The list knows what each quantity is made of, so volts times amperes can only land in watts. The proofs say on which side a product was rounded. Each figure in a device file is three texts: the amount with its unit, a mark (K known, E estimated, ? a guess) and where it came from.

## What came out

**All 21 stations pass, in the model: 16 test stations and 5 design checks.** The 12 stations here and the 9 of the Bench passed one full run on 20 December 2026, with the real program on the chip's model. With a motor in the house, the longest island lived 93.4 ms. Later that day the trip and house stations ran again with the question's new rule: 84.1 ms with the motor, and 98.4 ms at the most with any of the four kinds. The deep search, without the chip, found none of 74,000 over the 160 ms that the rule allows, and 140.1 ms at the longest with the program's question as it is now. The full output is in [`results/micro-inverter/verdicts.txt`](../results/micro-inverter/verdicts.txt), beside the factory files, the board and the heat map. [`viewer/`](../viewer/README.md) makes one page of all of it, to look through on a phone.

| Station | Verdict | Nearest limit |
|---|---|---|
| `schematic` | Pass: 105 voltages at pins checked | |
| `firmware` | Pass: 12.3 KB, the whole wait of 305.8 s, six faults inside the chip, 6.1 million ticks and none unlike the proved code. None of six chips that the factory didn't lock feeds the wires. Of 9 changes after the first start, none changes the settings profile. The lamp gives each number right. Run again on 20 December with the four profiles in the program | A write to a limit stops the drivers in 0.04 ms |
| `trip` | Pass: 15,232 islands, none missed. 3 false trips in 5,000 healthy runs, all with notches and ringing. 461 million ticks and none unlike the proved code. Run again on 20 December with the question's new rule and the mended model of the chip's pins | 76.6 of 160 ms. False trips 0.06 of 0.5 %. A tick takes 30.0 of the 35 µs that we allow, and 50 is the end |
| `relay` | Pass: a welded or a dead contact is caught each time | The contacts meet 0.79 ms from a crossing of the mains, and 1.2 is allowed |
| `jump` | Pass: the power ends 7.7 ms after a jump to 137 %. When the mains go and little load stays, the outlet reaches 285 V and is over 238 V for 0.6 ms | Where the grid's frequency slides by 3 Hz a second, 91.2 % of the power stays, and 90 is asked |
| `sun` | Pass: 99 % or more of the panel's best at each of five lights. The open panel on the coldest day: 45.6 of 64 V | 99.4 %, and 99 is asked |
| `house` | Pass: 53.7 ms with one inverter, 60.4 ms with two, 84.1 ms with a motor, 57.5 ms with one on its ramp, 81.3 ms with the motor and a flywheel, 98.4 ms with a fridge's compressor, 66.1 ms with a fan behind its own drive. Run again on 20 December with the question's new rule | 160 ms |
| `wave` | Pass: clean from a quarter load to full. Power factor 1.00. At most 99.7 % of the rated 250 W. 2.86 A at most into the house, of the declared 3 A, with a program that has forgotten its limits | Distortion 3.71 of 5 %. Power 99.7 of 100 % |
| `circuit` | Pass: five runs of ngspice. The currents at each node close within 0.09 % | Distortion 4.6 of 5 %. The transformer's flux, 332 of 390 mT |
| `board` | Pass: 235 x 130 mm, two faces, 0 open joints | The distances are the rules |
| `factory` | Pass: 7 files, read back piece by piece | Smallest hole 0.300 of 0.300 mm |
| `heat` | Pass: full power and 10 % more, at 50 °C, in a box that can be opened | The panel side's 12 V supply, 100.5 of 110 °C. The board, 102.8 of 130 |

The island that lived longest was solved twice, in the trip station's own model and in ngspice. The last power leaves after 73.5 ms by the one and 73.9 ms by the other. The program gives no more power from there on, and says 39 ms later that it has tripped. That is the 112.7 ms above.

### Four settings profiles

The device file carries four utilities' tables, and one program carries all four: BC Hydro's, Hydro-Québec's, FortisAlberta's and Hydro One's, from the PLUGS class's `settings_by_utility` (K). A test station takes one after a colon. On 20 December each profile went through the test stations `firmware`, `relay`, `jump`, `house`, the short `trip` on the chip's model, and a short deep search without the chip. These are twin results, not measurements:

| Profile | Island limit | Short `trip`, on the chip | Deep search, 14,400 islands | Motor in the house, `house` | Deep search with a motor, 7,200 islands | What fails |
|---|---|---|---|---|---|---|
| BC Hydro | 160 ms, its own | 98.7 ms | 60.0 ms | 93.4 ms in the full run | 143.9 ms | Nothing |
| Hydro-Québec | 2,000 ms, the class's | 1,663.7 ms | 1,626.8 ms | 1,321 ms | 1,322 ms | `trip`: 2 of 214 bad mains and 3 of 516 healthy runs. `jump`: 2 of 216 healthy runs cut off, without the chip, where 0.5 % is allowed. That came in on 21 December with the changes to the control code before the plug's rule, and the rule doesn't change it. The blades after a pulled plug pass since 21 December |
| FortisAlberta | 2,000 ms, the class's | 96.2 ms | 66.9 ms | 179.5 ms | 200.6 ms | Nothing |
| Hydro One | 2,000 ms, the class's | 101.9 ms | 66.3 ms | 139.1 ms | 169.2 ms | Nothing |

Hydro-Québec's islands are long because the program pauses in them: under 51 % of the voltage it gives no power and waits for the mains, and trips when its count runs out. The time runs to the trip, though no power flows in the pause. FortisAlberta's and Hydro One's wider windows of frequency let a motor hold an island longer: up to 200.6 and 169.2 ms in the search, against BC Hydro's 143.9. On 21 December a pause began to end when no crossing comes while the blades hold 34 V or more, the rules' touch limit. Under Hydro-Québec the blades are under 34 V 43.2 to 45.5 ms after the plug comes out, where they took up to 767 ms; the other three profiles give the same figures as before. [`control/`](../control/README.md) has the rule and its proof. [`GAPS.md`](../GAPS.md) has what fails, in open gap 28.

Three more things come from the same file, and none is a gate: [`papers_build/`](../papers_build/README.md) draws the box and writes the label, the declaration and the repair guide, [`materials/`](../materials/README.md) weighs what the device is made of, and [`requirements/`](../requirements/README.md) lists what the class asks of it, Secure and Circular too, with the station that checks each. The viewer shows both under Scores.

## What it found

The stations changed the design. Each of these was in the device file until a station refused it:

- The program fed the same side twice. If the mains go and almost nothing is on in the house, the voltage doesn't cross zero in time, and the program began a new half-cycle on the side where it already was. That fills the iron in the house's motors, which then throws the voltage up: over 238 V for 14 ms, where IEEE 1547 allows 3. The station had passed, for its limit was the varistor's own figure. Now no power is given after a missed crossing until the mains look healthy again.
- The output diodes rang to 550 V, and stood 600 V with no margin. They are 1,200 V parts now.
- The output diodes ran away in the heat. The board is 1.0 mm thick now, with pads to the floor of the box and more copper round the hot parts.
- The clamp held the switches on the panel's side only because the diodes in the model were slow. With quick ones, a switch saw 180 V, all that it was allowed. The clamp's resistors are 3.9 kohm now and not 5.6, and the switch sees 161 V. We found this because a planted fault, a resistor ten times too large, got past the station. Now it runs both kinds of diode, and so does the heat station.
- The filter and the bridge had more resistance than the trip station had taken as given.
- The firmware's first build crashed before it did anything: its start code copied past the end of an empty list. And the firmware station couldn't see a switch at the panel that stays on. A planted fault, a program that doesn't watch its crystal, got past it: when the clock stops, such a switch stays on for 4.3 ms, where the transformer bears 8.2 µs. The station measures that now. The program as it is keeps it to 4.5 µs.
- With the chip in the loop, the inverter sent 234.8 W, and the circuit check asks for at least 235 of the rated 250. The converter's sampling takes a little charge from each pin, which costs 0.4 % of the power. The control code asks for 2 % more current now.
- The house in the ngspice deck started with no current in its coil, which put the two island models 3 % apart. Both start from the same current now.
- The relays, the noise filter and the surge parts of 20 December changed parts that were right before. With the relays open, the chip's ground floats, and it read half of the mains until two resistors gave its pins a resting place. The noise filter kept 170 V on the blades after the plug was pulled. The surge parts moved the voltage for each distance on the board. [`GAPS.md`](../GAPS.md) has all of it, with figures from before and after.
- The varistor at the link stands at 90 °C, and the common coat is for 85. The heat station said nothing, since the file had no limit for a varistor. It has one now, and the part is the one with the phenolic coat.
- The circuit check took the panel's side and the mains' side as tied at one point. With the capacitors of class Y between them they aren't, and the station refused a sound design until it knew.

## Misses and false alarms

A miss is a faulty case that passes. A false alarm is a sound case that is refused. The score is 1, less the share of misses, less the share of false alarms.

| Station | Faulty cases missed | Sound cases refused | Score |
|---|---|---|---|
| `schematic` | 1 of 14 | 0 of 6 | 0.929 |
| `firmware`, then `trip` | 2 of 41 | 3 of 12 | 0.701 |
| `trip`, with the control code alone | 1 of 14 | 0 of 10 | 0.929 |
| `relay`, `jump`, `sun`, `wave`, `house` and the short `trip`, with the control code alone | 8 of 29 | 0 of 5 | 0.724 |
| `circuit`, with ngspice's answers spoiled | 0 of 8 | 0 of 4 | 1.000 |
| `circuit`, with faulty devices | 0 of 6 | 1 of 4 | 0.750 |
| `board` | 0 of 12 | 0 of 6 | 1.000 |
| `factory` | 0 of 12 | 0 of 4 | 1.000 |
| `heat` | 0 of 10 | 0 of 7 | 1.000 |

The stations with the control code alone do worst. Three of their eight misses are in the code that stops the power after a missed crossing or over 122 %: with any one of its three rules taken out, the standard run still passes, though other draws of the same station failed without the first of them. One more is the motor's own check: with its last step taken out, the quick stations pass. The deep search does catch it, with 1 of 7,200 islands at 165.6 ms, but the planted runs use the quick stations alone. The station needs a search that climbs towards the worst case. On 20 December the planted faults for the question ran again, with two more for its new rule. 4 of 7 were caught, and the one sound change passed. With the new rule taken out, the quick stations pass too, and `trip-deep-heavy` finds 129 of 74,000 islands over 160 ms, up to 468.9 ms. Held against the last cycle alone, it passes the quick stations too. Its second bound, twice the learnt half-cycle, may cover that, and no deeper run tried it.

The schematic check misses an output diode the wrong way round, which the circuit check catches. The trip station misses code that follows the mains' timing at once, with no smoothing. The firmware's two misses do no harm that the model can see: too little time to sample, where 1 nF at each pin feeds the converter, and the bridge's switches turned on before the others are off, in a program that always waits between the two. The sound changes that it refuses are three that take the quick trip's longest tick over the 35 µs allowed: the program built for size (38.1 µs), the converter sampling twice as long (37.3 µs) and one more wait for the flash (36.5 µs). The chip has little time left ([`GAPS.md`](../GAPS.md) row 14). A crash that left the relays closed got past it on 20 December: the drivers were off, and the relays waited 4.3 ms for the watchdog. Now the relays have to open within 1 ms of the drivers, and both cases of a crash are caught. The circuit check refuses a transformer with a fifth less inductance: in an island, one net reaches 7.2 V, and the schematic check was told 6.

Faults that another model planted, and a third one judged blind, say more. The stations were frozen before each set was run. Here the Bench's stations, the schematic check, the trip station and the rules for the control board judge together:

| Set | Planted by | Faults missed | Sound changes refused | Score |
|---|---|---|---|---|
| [1](../results/faults/set-1.json) | Claude Sonnet 5.5 | 10 of 27 | 0 of 15 | 0.63 |
| [2](../results/faults/set-2.json) | Claude Fable 5.2 | 8 of 27 | 0 of 15 | 0.70 |
| [3](../results/faults/set-3.json) | Claude Fable 5.2 | 5 of 28 | 4 of 15 | 0.55 |

The share of faults caught went from 63 % to 70 % to 82 %. The last set was also the first in which sound changes were refused, so its score is the lowest. After each set we wrote rules for what had got through.

- **The 18 misses of the first two sets** lay on or beside the control board, or in the program's settings. No station looked there.
- **The 5 of the third** were three resistors with a body too small for their heat or voltage, a regulator that is told to stay off, and a diode the wrong way round in the circuit that reads the panel.
- **Two of the four false alarms are mended.** The noise deck left out a capacitor that hangs on the control board's ground, and a rule took a relay's coil to have a plus and a minus.
- **The other two stand.** The schematic check says that a supply pin behind a 10 ohm filter has no supply. And it refuses a pin that can see 4.5 V in a surge, behind 998 kohm, which holds the current under half a milliamp.

All 23 misses are caught now, and 2 of the 45 sound changes are still refused. The rules were written after the faults, so that says nothing about the next one. A fourth set would.

We chose the other cases ourselves, so a score of 1 means that a station catches what we thought of. Some stations were mended after a case got past them, and scored again: the circuit check missed the clamp's resistor and an answer that was no number, the firmware station missed a dead crystal and a crash that leaves the drivers on, and the heat station refused better potting because its solver didn't come to rest. On 20 December 2026 the heat station passed a lid against a hot panel, for its planted cases ran on cells twice as large, where parts come out cooler. They run on the design's own grid now. Two cases that were faults while silicone filled the box are sound now, and harder ones took their place.

## What it doesn't know

- **The test is ours.** The house is resistors, coils and capacitors in parallel. The station `house` adds one motor or one more inverter, and a street with many was never tried. The search for the worst island tries many, and proves no limit.
- **The program never ran on a real chip.** The model of the chip is our own, and the same hands wrote the program. A fact about the clocks, the timers or the converters that we got wrong is wrong in both. [`chip/README.md`](../chip/README.md) says what is checked and what isn't.
- **The motors are four, and three are partly guessed.** The deep search tried 74,000 islands with each, without the chip, and none went over 160 ms. The longest lived 140.1 ms with the file's motor, 142 ms with the same motor and a flywheel of five times its energy, 129.2 ms with a fridge's compressor and 71.4 ms with a fan behind its own drive. Most figures of the last three are guesses. A house with several motors at once was not tried. The rule's usual test has no motor. [`GAPS.md`](../GAPS.md) says what the program does about them and what didn't work.
- **The panel is one curve.** It follows the light, but not shade on a part of it or its own heat. The tracker finds the one best point there is.
- **The relays' contacts don't bounce, and their own spread is a guess.** Their sheet gives the longest times only.
- **ngspice replays the program's orders.** The program and the circuit answer each other, step by step, in the trip station's own circuit model. ngspice then solves the same island with the orders that the program gave, so it checks the circuit and not the loop. The two voltages stay 0.11 % apart.
- **Many figures are typical ones.** Of the 376 that carry a mark in the device file, 149 are known from a source, 151 are estimates and 76 are guesses. The transformer's leak, its stray capacitance and the diodes' recovery matter most.
- **The circuit check allows 5 %** between a part's law and ngspice's answer. That is loose, because summing the fastest ringing is the hard part.
- **The heat rests on the lid.** It has to stand in open air. Against a hot panel the same board fails. The films of air come from textbook formulas.
- **No fire test.** A real inverter needs one.
- **The copper is fine for its thickness:** 0.25 mm tracks and 0.3 mm holes in 70 µm copper. Ask the factory first.

## Run it

```bash
bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //twin //fullrun:carry
```

```bash
bazel-bin/fullrun/carry bazel-bin/twin/twin out
```

This took us about 30 minutes on 20 cores, with 12 GB of disk. It needs Rust with its component `rust-src`. ngspice can need about 20 GB of memory. ngspice runs in the image `kicad/kicad:10.0.9-full` with no network. To run one station:

```bash
bazel-bin/twin/twin devices/micro-inverter.json heat out
```

The stations `firmware`, `trip` and the two for the circuit take the program's folder as a fourth argument. Without it, the trip station runs the control code as Rattle compiles it for this computer, which is ten times faster:

```bash
bazel-bin/twin/twin devices/micro-inverter.json trip-quick out out/firmware
```

The stations `relay`, `jump`, `sun`, `house` and `wave` each have a short form, such as `relay-quick`. `trip-deep` looks for long islands from ten seeds and without the chip, and `trip-deep-two`, `trip-deep-motor`, `trip-deep-heavy`, `trip-deep-fridge`, `trip-deep-drive` and `trip-deep-ramp` do so in harder houses. `trip-healthy` runs the trip station's healthy cases, the runs held as long as the tables ask among them, with the code and, given the program's folder, with the chip, and counts the false trips of each kind; `trip-healthy-quick` runs those of the short trip. `trip-healthy-trace`, `trip-healthy-trace-quick` and `trip-island-trace` write what the watch over the crossings saw in chosen runs. Each station writes what it found to `findings-STATION.json`: the part or net, the figure and its limit.

A test station takes one of the device file's settings profiles after a colon. Without one, it runs BC Hydro's, the first. The station's findings then carry the profile's name, as `trip-hydro-quebec`:

```bash
bazel-bin/twin/twin devices/micro-inverter.json:hydro-quebec trip-quick out/hydro-quebec
```

With `KIRCHHOFF_KEPT` set to a folder, a station whose figures and files are all as they were gives the answer that it gave before, at once. `kept:trip,relay` runs nothing and says which answers still hold, and what changed for the others. `trip-bits-few` checks that the chip's short ways change nothing. With `KIRCHHOFF_PROGRESS` set to a file, the twin writes there how many of its runs are done, how many were outside their limit, and the first of those in words. It's one line of JSON, new every 2 seconds, and changes neither the answer nor what is printed. A run outside its limit is not yet the verdict. `bazel build //twin:twin.trial` builds without the proofs, for trials. See [`SPEED.md`](../SPEED.md).

The exit code is 0 for a pass, 1 for a fail, and 2 if the station couldn't work. To plant faults in the stations:

```bash
bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //spoil //firmware_planted //cortexcheck
bazel-bin/spoil/spoil bazel-bin/twin/twin schematic
```

The same program takes `board`, `circuit` and `devices`. `bazel-bin/firmware_planted/firmware_planted bazel-bin/twin/twin bazel-bin/cortexcheck/cortexcheck OUT` plants faults in the program, and takes about an hour. `bazel-bin/planted/control OUT` plants them in the control code, and builds a twin for each. The stations `trip-planted`, `factory-planted` and `heat-planted` plant their own.
