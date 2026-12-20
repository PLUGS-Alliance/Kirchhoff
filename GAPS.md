# What stands between this inverter and a real one

The design in `devices/micro-inverter.json` is a paper device. Nothing was built or measured. This list has every gap that we
know of, the worst first: what could hurt somebody, then what changes how the circuit works, then what it costs and how long
it lasts. `H` and `M` numbers are the requirements and the figures of merit of PLUGS's draft for this class.

State: **closed** means that the part or the code is in the design and a room shows its effect. **Measured** means that a room
shows the gap, and the design still has it. **Scoped** means that we know what to do and haven't done it.

## Closed or measured in this run

| # | Gap | What it does to the circuit | Before | After | State |
|---|---|---|---|---|---|
| 1 | No relay (H11) | With both contacts open, the controller's ground floats halfway between the lines. Each sense pin sees half the mains, and one goes under 0 V | The chip reads 50 % of the mains and would never start | Two resistors hold the pins at half the supply, and it reads 100 % | closed |
| 2 | No check for a welded contact (H11) | One contact closes alone. If the other has welded, the link fills through the bridge's own diodes | Not possible | Link at 11 V when sound, 168 V when welded | closed |
| 3 | Contacts that close at any moment | The filter and the link fill in one rush | 13.5 A at the mains' peak | 0.2 A at the zero crossing | closed |
| 4 | Surge | The varistor at the plug holds 761 V at 6 kV, and the filter rings on top of that. The old file said 395 V, which is its figure at 50 A, and the surge is 2,400 A | 1,102 V on 600 V switches at 6 kV, and 676 V at 1 kV | 415 V at 6 kV, with a second varistor at the link | closed |
| 5 | The fuse in a surge | The varistor stands behind the fuse, so the surge goes through the fuse too | 67 A2s, and the 4 A fuse melts at 47. One storm and the inverter is dead | 6.3 A, which melts at 129. The mains tracks grew from 1.0 to 1.3 mm, with a new proved row in the copper table | closed |
| 6 | Radio noise (H20) | Each switch pushes current through stray capacitance into the earth. A filter for distortion doesn't stop that | 37 dB over the limit for homes | 7 dB under it, with a second choke, three film capacitors and three of class Y | closed up to 5 MHz |
| 7 | The blades after unplugging (H11) | The new filter holds five times the charge. With one relay welded, the old resistors leave 170 V on the blades after 0.1 s | 40 V in the old design, and 34 V is allowed | 24 V, with one relay welded | closed |
| 8 | A power part that fails shorted (fire) | The fuse has to melt before the tracks do, and within what it can break | 494 A2s let through, and the tracks stand 160 | Each of 24 shorts melts the fuse, the slowest in 8.9 ms, and the tracks stand it | closed in the sums |
| 9 | One bleeder resistor that fails open | Nothing else empties the filter | 147 V on the blades after 0.1 s | 8 V | closed |
| 10 | The clamp diode's heat | On the sheet's greatest figures it loses twice what typical ones say | 124.5 of 125 degC in the heat room, and over the limit on a finer grid | A diode of 2 A that may reach 150 | closed |
| 11 | The relay in the heat | The old relay was for air of 85 degC, and the air in the box is at about 81 | 4 degrees to spare | One for 105 degC. It may take 15 ms to close, so the program waits longer | closed |
| 12 | The control board | No room looked at it: grounds that hang on nothing, a divider past the chip's range, a driver's two inputs swapped | 10 of 27 planted faults got through, all of them on or beside this board | 199 rules, which also follow each order of the program to its switch and each reading to its source. Newly planted faults that get through: 8 of 27, then 5 of 28 | closed for what is known |
| 13 | Loss from all of that | The contacts, the second choke and the bleeder take power, and the two coils hold 0.8 W for as long as it runs | 19.2 W lost at full load, 93.5 % on the weighted mean | 20.0 W and 93.2 %, and 0.8 W for the coils on top | measured |
| 14 | No ramp (H1) | After an outage, every inverter of a street comes back at once | Full power within a second | 300 s, and 2.7 % of the rated power in any second, where 20 % is allowed | closed |
| 15 | No fast stop (H12) | Mains that jump to 137 % have to end the power within 17 ms | 37 ms | 9.2 ms | closed |
| 16 | No tracker | The panel's voltage was fixed, so in weak light the inverter asked for power that wasn't there | 50 % of the panel's best, on the mean of five lights | 99 % or more at each of them | closed |
| 17 | Direct current in the output (H13) | The chip's two converters read the two sides of the current a little differently | 19.6 mA, which is 0.94 %, and 0.5 % is allowed | 1.3 mA | closed |
| 18 | Two inverters in one house | Each one pushes the frequency, and they could hold each other up | Not tried | 64 ms at the longest | closed |
| 19 | **A motor in the house** | Its rotor turns on and holds the frequency. The program looks for an island by pushing the frequency | An island of 1.5 s, and 56 % of them over 0.16 s | About 2 % of them over 0.16 s, and up to 0.75 s at the worst that a search found | **measured, and open**. Standard tests for islands have no motor |
| 20 | The varistor at the link in the heat | It stands at about 90 degC. The common coat is for 85 | Nothing looked at it, for the file had no limit for a varistor | The same part with the phenolic coat, for 125. We allow 105 | closed |
| 21 | The mains go and little load stays | The trip room drew loads near the inverter's power, for those live longest. With less, the current has nowhere to go, and the voltage rises for everything in the house | 1,121 V at the outlet in an audit's run of the old design, whose model had no varistor. No room judged it | 334 V at the worst of 8,000, and the power ends 6.2 ms after 137 %, where 17 is allowed. The room `jump` judges it | closed for the inverter, see open gap 16 |
| 22 | The box was full of silicone (M12) | It carried the heat to the walls. It also held every part fast, so nobody could mend the inverter or take it apart | 3.2 kg, of which 28 % had a place to go | 1.6 kg, and 96 %. Blocks under 21 more parts, and blocks from the lid to 12. The board is at 104 of 130 degC at most, and 106 on a finer grid, where the filled box had 118. Open gap 17 is what the silicone also did | closed in the heat room |
| 23 | Nobody could name the program (C4) | A certificate holds for one version of the program. The build said how large it was and nothing else | No hash, no version, no list of what is in it | `firmware/release.py` builds it twice and gets the SHA-256 of the record. The device itself can't say it yet, see open gap 18 | closed for the build |
| 24 | Nothing said what it is made of (Circular) | No grams of any metal, so no word on critical minerals or on what a recycler gets | Nothing | [`materials/`](materials/README.md) has each part, the copper from the routed board, and four lists of critical minerals. 1.08 kg of aluminium, 88 g of copper, half a gram of silver. 27 % of the mass is a guess | measured |

## Open

| # | Gap | Why it matters | What to do |
|---|---|---|---|
| 1 | Nothing is measured | Every room checks one calculation with another. Both can be wrong in the same way | Build the power stage on a bench. Measure losses, the link, the clamp and the noise, and put the figures beside the rooms' |
| 2 | No protective earth | The box is metal, and the plug in the file has two pins. A fault inside could put mains on the box | A third pin, a bond to the box, and its test current. Then the noise room again, for the earth changes the path |
| 3 | Surge has no requirement | The class draft doesn't name a surge. The Bench uses 6 kV (IEEE C62.41.2, category B) as a gate of its own | PLUGS decides whether the class asks for it, and how hard |
| 4 | Other provinces (H7, H8) | The trip settings are for BC Hydro. Ontario, Quebec and Alberta ask other times, and Quebec asks an inverter to stay for minutes where BC asks it to leave | A settings table for each utility, and the trip room on each one |
| 5 | Fire beyond the fuse | The room says that the fuse melts. It doesn't say what a varistor or a capacitor does in those milliseconds | A fuse with a thermal link beside each varistor, then a test |
| 6 | Enclosure | The heat room has a box as a block, and now blocks that come down from its lid. There is no drawing, seal, vent, cable entry or mount | A parametric box from the same device file, then the heat room on that |
| 7 | Price | The power parts come to about US$50 at 1,000 pieces. 14 of 70 prices were read from a listing, and the others are estimates or guesses. The control board and the assembly have none | Quotes for the 40 parts that carry the cost |
| 8 | Life | Electrolytic capacitors at about 80 degC. Their sheet says 8,000 hours at 105 | A life room: ripple and heat by the hour over a year |
| 9 | Radio noise above 5 MHz, and radiated | The layout decides there, and no deck knows the layout | Inductances from the routed board into the deck |
| 10 | Touch and fast bursts (IEC 61000-4-2 and 4-4) | They come in through the plug and the box, at the chip's pins | A deck with the control board in it |
| 11 | Links to the utility and the owner (H2, H19), metering | No radio, no display, no meter on the board | Choose the interface, then the board again |
| 12 | The feeder and fleets | Two inverters in a house were tried. Many on one transformer were not | A model of a street, with this control code in each inverter |
| 13 | The chip's program in an independent emulator | The same session wrote the program and the model of the chip | Renode, which has its own model of this chip. It needs a download, and nobody has said yes to that |
| 14 | The chip has little time left | The longest pass of the control takes 34 of the 35 us that we allow, and 50 is the end. What we add next may not fit | Move the tracker out of the fast loop |
| 15 | Standards tests | H17 and H18 need an accredited laboratory | Later, and the rooms can say which tests are the risk |
| 16 | What the house sees in such an outage | The outlet can stand over 137 % of its peak for up to 21 ms, and reach 334 V where 170 is normal. Lamps and chargers on the same circuit see it | The class draft needs a limit for this, as it has none. Then a lower varistor, or a faster way to empty the filter |
| 17 | What the silicone also did | It kept water out and held the large parts still. The box that opens does neither, and no room looks at water or shaking. The blocks stand close to wires that switch, so the noise may change too | A gasket, a coat on the board and a strap on the large parts. Then the noise room with the blocks in its deck |
| 18 | The factory's port (C2, C4) | J3 brings out the chip's debug wires, and nothing locks the chip. Whoever opens the box can read the program or load another, and it starts whatever it finds | Pads in place of the header, and the chip's write and read-out protection set in the factory. The highest level can't be undone, and then nobody can read the program to check its hash. So the lamp has to blink it |
| 19 | No update, and nobody says why (C10, C14) | No link is the safest link, and in Quebec an update ends the certificate. But a flaw then means a new inverter, and no maker has promised one | A published reason, a date, a free swap, and a page where weaknesses are reported |
| 20 | No most that it declares (H3) | It sends 103.8 % of its 250 W at the end of the ramp. Nothing says what the most is, and no room asks | A declared greatest current, held by the program, with a program that asks for too much as the planted case |
| 21 | The makers don't say | Of 38 kinds of part, one has a full declaration of materials that we could open. 31 masses are guesses | Choose parts with a declaration and count it in the Bench. Weigh one of each, beginning with the two chokes, which hold half the copper |
| 22 | Where it goes at its end | No province that we read names an inverter in its rules for electronics. Nobody publishes how long such a box takes to open | Ask Alberta's recycling authority. Time one person with one box |
| 23 | Secure and Circular have no score | The Bench scores power circuits. It gives the box, the control board and the program, so a design can't win or lose on those | The whole device as the hand-in, then the requirements as gates and the share with a place to go as a figure of merit |

## Why gaps get in

Twelve causes came up again and again. Each has a fix that works for the next device too.

1. **The rooms test what the builder thought of.** No room read the requirements, so nothing said that a relay was missing. Fix: `bench/complete.py` has the functions that the class needs, and looks for a part for each.
2. **Figures stand beside the parts, typed by hand.** The filter's 200 nF was a line of text. A changed capacitor would not have changed it. Fix: `family.derive` works them out from the parts.
3. **Rooms know this design by name.** The circuit room looked for `C24`. A new part was an error, or took an old part's figures. Fix: `bench/deck.py` reads what a part is and where it stands. The twin's own rooms are partly moved over.
4. **One author for the device, the rooms and the faults.** The blind spot of one is the blind spot of all. Fix: faults by another model that never sees the rooms, and a second model that judges them blind. Three sets scored the twin 0.63, 0.70 and 0.55. It catches more each time, and in the last one it also refused 4 of 15 sound changes ([`twin/README.md`](twin/README.md)).
5. **Typical figures where the worst decides.** The clamp diode passed on a typical figure and fails on the sheet's greatest. Fix: the catalogue gives the greatest where the sheet has it.
6. **A pass without an error bar.** The clamp diode passed at 124.5 of 125 degC, and a finer grid gives 125.5. The longest island was 102, 121 or 148 ms, by the seed of the search. Fix: run the room again finer, or with other seeds, and ask for a margin larger than the difference.
7. **A part is checked by itself, and it changes the others.** The relay broke the sensing, the noise filter broke the discharge, the surge part moved the voltage for every distance on the board. Fix: after each change, all rooms run again.
8. **Silence where a figure is missing.** A unit that the reader didn't know came out as a plain number. A loss that couldn't be read counted as 0 W. A part under an old name was skipped. Each of these made a room pass. Fix: what a room can't read stops it. `bench/test.py` holds the cases from this run.
9. **A rule that finds nothing to judge.** The rule for the drivers' supply looked for a ground by its name, and a small tie stood between. It never ran, and it looked like a pass. Fix: each rule has to have judged something, or the room fails.
10. **Two halves that are right, and nobody follows the wire between them.** The program was checked against a model of the power stage, and the power stage against the sums. A driver with its two inputs swapped passed both. Fix: `bench/small.py` follows each order from the chip to the switch that moves, and each reading back to what it measures.
11. **A rule that fits this design too closely.** A rule took a relay's coil to have a plus and a minus, and refused a sound board. Fix: plant sound changes beside the faults, and count what is refused.
12. **Two of the four parts had no reader.** Safe had rooms from the start. Secure and Circular were on no list, so a box full of silicone passed every room and an open debug port was nobody's business. Fix: [`requirements/`](requirements/README.md) has each requirement of the class with its state, and the scorecard shows those that nobody covers.
