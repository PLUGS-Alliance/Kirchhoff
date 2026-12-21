# Test stations and design checks

Generated from [`bench/stations.json`](bench/stations.json) by `python3 bench/stations_table.py`. Do not edit by hand.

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
| `completeness` | Is there a part for each function that the class needs? | the bill of materials | bench/complete.py |
| `circuit` | Do the real part values do what the other stations took as given? | the part values in ngspice | ngspice, outside the stack |
| `board` | Can it be placed and routed with every distance, width and joint? | the layout | the proved board crate |
| `factory` | Do the factory files say the same board? | the Gerber, drill, parts and placement files | reading them back |
| `firmware-settings` | Are the settings locked and the ones the profile names? | the program's settings | reading the build |
| `papers` | Are the papers in step with the device file? | the box drawing, label, declaration and repair guide | papers/build.py |
| `materials` | What is it made of, and how sure is each mass? | the bill of materials and the routed copper | materials/room.py |
| `heat-estimate` | An estimate of each part's temperature, from the heat station's answer for the reference | a hand-in's losses | bench/score.py |
