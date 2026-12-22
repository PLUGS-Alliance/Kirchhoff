# Test stations and design checks

Generated from [`bench/stations.json`](bench/stations.json) by `bazel run //classspec:stations_table`. Do not edit by hand.

What judges the device, sorted in two kinds. A test station copies one rig of a laboratory: the rig is named, with the standard's test that it runs, so a laboratory can see what equipment running the Bench for real needs. A design check reads files alone (a schematic, a layout, a bill of materials, factory files, a declaration) and has no rig behind it. `read` says how we know the standard's test: own text, secondary (read in something that quotes it) or not read. Naming a test never means that the twin runs it as the standard says, or that anything here is certified. In code, the key `station` names either kind.

**16 test stations and 12 design checks.** In the code, files and the viewer, the word `station` names either kind.

## Test stations

| Station | What it asks | The rig it copies | The standard's test | How we know the test |
| --- | --- | --- | --- | --- |
| `firmware` | Does the real program start, wait its five minutes, keep its time and fail safe? | the control board on a bench supply, a debug probe and a logic analyser, with faults put in: the crystal stopped, a bit of the flash flipped, the program hung | the fail-safe checks of a safety program, in the manner of IEC 60730-1 Annex H | not read |
| `trip` | Does it let go in time in every island, and hold on when the mains are healthy? | a grid simulator with an adjustable RLC load bank tuned to the inverter's power | the unintentional islanding test of IEEE 1547.1 and UL 1741, and BC Hydro's 0.16 s | secondary |
| `house` | Does it let go with a second inverter or a motor in the house? | the islanding rig with a motor, a second inverter or an inverter on its ramp beside the load bank | none: the standard islanding test has no motor. Ours | own text |
| `relay` | Is a welded or dead contact caught first, and do the contacts meet near a crossing of the mains? | a grid simulator, with one contact of the relay held closed or held open, and a scope on the contacts | the check of the isolating relays before connection, in the manner of DIN VDE V 0126-1-1 | secondary |
| `jump` | Is the power gone within 17 ms of a jump, and are the blades safe soon after the plug is pulled? | a grid simulator that steps the voltage, a scope on the output, and a rig that pulls the plug | Hydro-Québec E.12-07's 0.017 s at 137 %, and the plug-pull test of DIN VDE V 0126-95 | own text for E.12-07; secondary for VDE |
| `sun` | Does it take what the panel can give, in any light, and start slowly? | a programmable DC source that follows a panel's curve, and a grid simulator | the tracking efficiency test of EN 50530, and the ramp of IEEE 1547 | secondary |
| `wave` | Is the current clean, and how much direct current is in it? | a power analyser on a grid simulator, from a quarter load to full | the harmonic and direct-current limits of IEEE 1547 and BC Hydro's DGTIR-100 | secondary |
| `loads` | Distortion, power, losses and peaks from a quarter load to full | a panel simulator, a grid simulator and a power analyser at 25 to 100 % load | a weighted efficiency at fixed loads, in the manner of the CEC test | secondary |
| `heat` | Is each part below its ceiling, in still air at 50 degC? | a thermal chamber at 50 degC with thermocouples on the parts, at full power and 10 % more | the temperature test of CSA C22.2 No. 107.1 and UL 1741 | not read |
| `surge` | Does it stand a surge, and does the fuse outlast it? | a combination-wave surge generator, 1.2/50 us and 8/20 us, through 2 ohm | IEC 61000-4-5 at 1, 2 and 6 kV between the blades | secondary |
| `closing` | How large is the rush when the contacts close? | a grid simulator and a current probe, closing the contacts at six moments of the cycle | an inrush test, ours | own text |
| `weld` | Does the link tell a welded contact from a sound one? | the relay rig with one contact held closed, and a voltmeter on the link | as for relay | secondary |
| `sensing` | Does the chip read the mains while the relays are open? | a grid simulator and a scope on the chip's sense pins, with both relays open | ours | own text |
| `unplugged` | What voltage is on the blades 0.1 s after the plug is out? | a plug-pull rig with a scope across the blades, also with one relay held closed | the plug-blade voltage test of DIN VDE V 0126-95 and UL 3700 | secondary |
| `noise` | Is the noise on the mains under the limit for homes? | a line impedance stabilisation network and an EMI receiver | conducted emissions of CISPR 11 and ICES-001, group 1, 150 kHz to 5 MHz | secondary |
| `broken` | Does the fuse melt before the tracks, and are the blades still safe? | a single-fault rig: each power part shorted in turn, each bleeder resistor opened, with the fuse and the copper watched | the single-fault conditions of IEC 62109-1 and CSA C22.2 No. 107.1 | not read |

## Design checks

| Check | What it asks | What it reads | Who answers |
| --- | --- | --- | --- |
| `schematic` | Is every pin wired, insulated, and inside its voltage limits? | the schematic | the proved circuit crate |
| `small` | Does each order of the program reach its switch, each reading come from what it stands for, each ground lead home? | the control board's schematic | 199 rules |
| `stage` | Does the transformer empty in each period at the mains' peak? | the power stage's values | hand formulas |
| `ratings` | Are the steady currents and voltages under each part's sheet? | the bill of materials | hand formulas |
| `completeness` | Is there a part for each function that the class needs? The musts are gates, the rest is information | the bill of materials | gates/ |
| `circuit` | Do the real part values do what the other stations took as given? | the part values in ngspice | ngspice, outside the stack |
| `board` | Can it be placed and routed with every distance, width and joint? | the layout | the proved board crate |
| `factory` | Do the factory files say the same board? | the Gerber, drill, parts and placement files | reading them back |
| `firmware-settings` | Are the settings locked and the ones the profile names? | the program's settings | reading the build |
| `papers` | Are the papers in step with the device file? | the box drawing, label, declaration and repair guide | papers_build/ |
| `materials` | What is it made of, and how sure is each mass? | the bill of materials and the routed copper | checks/ |
| `heat-estimate` | An estimate of each part's temperature, from the heat station's answer for the reference | a hand-in's losses | circuit_stations/ |

## Stage 4's test facility

Stage 4 tests built units in a simulated facility of 14 test stations on 10 rigs. Each limit is read from the specification under the default profile.

| Station | What it reads | Limit | The rig | The standard's test |
| --- | --- | --- | --- | --- |
| `bond` | ohm from the earth pin to the box | at most 0.1 ohm | safety tester, earth bond: 1 to 40 A at up to 8 V | IEC 60335-1 cl. 27.5 and CSA C22.2 No. 0.4, as the stage 4 paper reads them: 25 A for 2 min, at most 0.1 ohm |
| `withstand_box` | mA from the mains (line and neutral joined) to the box | at most 1 mA | safety tester, AC withstand: 0 to 5 kV, current to 20 mA | CSA C22.2 No. 107.1 dielectric withstand: 1000 V + twice the rated voltage for 60 s |
| `withstand_panel` | mA from the mains to the panel's side, across the three Y capacitors | the known-good mean and 25 % | safety tester, AC withstand: 0 to 5 kV, current to 20 mA | CSA C22.2 No. 107.1 dielectric withstand: 1000 V + twice the rated voltage for 60 s; the trip is the known-good mean + 25 % (synthesis, conflict 11) |
| `insulation` | Mohm from the mains to the panel's side, at 500 V DC | at least 100 Mohm | safety tester, insulation resistance: 50 to 1,000 V DC | UL 817 cl. 89, as the stage 4 paper reads it: at least 100 Mohm at 500 V DC |
| `touch` | mA from the panel's leads to earth through the UL network, at full power | at most 0.5 mA | leakage meter with the UL network, 1,500 ohm and 0.15 uF, on a grid source | PLUGS class draft, as the stage 4 paper's H1 and H2 read it: at 132 V, 110 % of the rated voltage, on both polarities, at most 0.5 mA |
| `heat` | K left under the ceiling of the hottest part, against its rating | at least 0 K | thermal chamber, 1 K, with type K thermocouples, 1 degC, and a panel simulator at full power | UL 817 heating, as the stage 4 paper reads it: at least 4 h, to a steady state; each part under its rating |
| `trip_voltage` | s from a step to 121 % of the rated voltage until the output stops | at most 0.16 s | grid simulator, 0.1 % + 0.2 % of 300 V and 0.01 % of the frequency, with an oscilloscope | BC Hydro DGTIR-100 App. D, Table 2: over 120 %, off within 0.16 s; the method of IEEE 1547.1-2020 |
| `trip_frequency` | Hz at which it stops, on a slow rise of the frequency | at most 61 Hz | grid simulator, 0.1 % + 0.2 % of 300 V and 0.01 % of the frequency, with an oscilloscope | BC Hydro DGTIR-100 App. D, Table 3: off at 61 Hz |
| `reconnect` | s from the mains' return until it feeds again | at least 300 s | grid simulator, 0.1 % + 0.2 % of 300 V and 0.01 % of the frequency, with an oscilloscope | BC Hydro DGTIR-100 4.1.9.4: at least 300 s after the mains come back |
| `island` | ms that it runs on into a matched RLC load after the mains open | at most 160 ms | grid simulator with an RLC load tuned to a quality factor of 1.0 | BC Hydro DGTIR-100 4.1.9.3: off within 0.16 s of the island; the load's quality factor 1.0 |
| `distortion` | % total distortion of the current at full power, against the rated current | at most 5 % | power analyser, 0.1 % of the reading + 0.05 % of the range | IEEE 1547-2018, its limit on the current's distortion, read second-hand: at most 5 % |
| `direct` | mA of direct current in the output at full power | at most 10.42 mA | power analyser, 0.1 % of the reading + 0.05 % of the range | IEEE 1547-2018, its limit on direct current, read second-hand: at most 0.5 % of the rated current |
| `unplug` | ms from pulling the plug at full power until the blades stay under 34 V | at most 100 ms | oscilloscope on the blades, with a relay that pulls the plug | PLUGS class draft H11: under 34 V within 100 ms, also with line and neutral swapped |
| `dead_off` | V to earth on the inner side of each relay, through 1,500 ohm, with the unit off | at most 34 V | grid source wired straight or with line and neutral swapped, and a voltmeter through 1,500 ohm | PLUGS class draft C5 and the stage 4 paper's H9: dead when off, also on an outlet with line and neutral swapped |

## How the word changed

Until 21 December 2026 the twin and the Bench called each of these a *room*. The twin's README counted 21: 12 of the twin and 9 of the Bench. They are 16 test stations (`firmware`, `trip`, `house`, `relay`, `jump`, `sun`, `wave`, `heat`, `loads`, `surge`, `closing`, `weld`, `sensing`, `unplugged`, `noise`, `broken`) and 5 design checks (`schematic`, `small`, `circuit`, `board`, `factory`). The other 7 design checks above were not among the 21. A tool made the change, and each call it made is below with its reason.

- **By kind in prose.** "The heat *room*" became "the heat station" and "the schematic *room*" "the schematic check", by each id's `kind` in this file. Where the text meant either kind, it says "station". Why: the brief asked for the two words, and this file already sorted every id.
- **`station` in code and data.** Every identifier and JSON key says `station`, `stations`, `Station` or `STATIONS`, for either kind. Why: a key that changed with the kind would split one list in two, and the `about` above already said so. Python and its Rattle ports changed alike, with their golden files, so both still write the same bytes.
- **Files that moved.** *bench/rooms.py* to `bench/stations.py`, *tests/rooms.py* to `tests/stations.py`, *gates/src/rooms.rs* to `gates/src/stations.rs`, *circuit_stations/golden/rooms.json.part1* and *.part2* to `stations.json.part1` and `.part2`. *materials/room.py* became `materials/check.py`: it reads files, so it is a check. *circuit_stations/src/room.rs* became `circuit_stations/src/station.rs`: one station's record (`Station`, `Finding`), beside `stations.rs`, which runs them.
- **Names that met a `station` already there.** In `bench/stations.py`, *STATIONS* held what each station runs (bench/circuit.json's `stations`); it is `SETTINGS` now, so that *ROOMS* could become `STATIONS`. Elsewhere the local name gave way: `step` for a step of the engine's run (its type is engine.json's `Station`), `ran` in circuit_stations' `judge` (the modules `station` and `stations` both stand there), `got_one` in stage 1's port, `seen_at` and `tally` in classspec's scorecard, `judged` in the engine's trip adapter, `visit()` in tests/carry.py. Why: a shadowed name compiles and can read the wrong value.
- **A margin or a space is that word now.** "*Room* under the hottest part's limit" is "Headroom under the hottest part's limit"; "the least *room* under any hard limit" is "the least headroom"; "*room* to spare" is "margin to spare"; "*room* for" is "space for". Variables too: `headroom` (the engine's heat figure, stage 4), `span` (how far the twin slides the frequency), `space` (the box's free volume in materials/check.py). Why: these never meant a station.
- **The desk.** The folder where `claude` answers a Bench prompt is `OUT/desk`, and its variable `BENCH_DESK`. Why: it is a work folder, not a station.
- **A device's grade.** The twin's findings file now says `station` (its own name, such as `trip`), and grade.py and the engine set `station` to the name asked (`trip-quick`) in place, as they did before. *failed_rooms* became `failed_stations`, which grade.py, the engine and the MCP tool already listed, so a hand-in's failed stations now show there.
- **The viewer** heads each card "Trip station" or "Schematic check", and ends each figure the same way, from the `kind` here.
- **Left as they were.** "*room* temperature" in part sheets. The living *room* and the dining *room* of stage 6's house. The Bench's prompt, `bench/brief.md` ("the least *room* under a part's greatest temperature"): the kept answers were asked with it, as for a stage's prompt; no stage prompt held the word. A model's own answer (results/bench/sonnet-5-5-round-1.json) and everything under results/stages/. layout/'s field *room*, the space a part's copper needs, which twin/src/build.rs sets: layout/ is not renamed. The run logs in runs/: they are history, as git's is.
- **Kept results.** results/micro-inverter/ and results/bench/ were renamed as text, not run again. The graders' hash and the limits file's hash changed with their words, so the kept stamps are older than the code until the next full run. Stage 4 looks for stage 1's prediction by the words "headroom under the hottest part"; results/stages/01-design/ still has the old words, so stage 4 matches no heat prediction there until stage 1 runs again.
