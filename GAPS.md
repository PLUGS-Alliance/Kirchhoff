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
| 4 | Surge | The varistor at the plug holds 513 V at 2 kV and 700 V at 6 kV, and the filter rings on top of that. The old file said that it holds 395 V | 1147 V on 600 V switches at 6 kV, and 696 V at 1 kV | 439 V at 6 kV, with a second varistor at the link | closed |
| 5 | Radio noise (H20) | Each switch pushes current through stray capacitance into the earth. A filter for distortion doesn't stop that | 37 dB over the limit for homes | 7 dB under it, with a second choke, three capacitors of 330 nF and three of class Y | closed up to 5 MHz |
| 6 | The blades after unplugging (H11) | The new filter holds five times the charge. With one relay welded, the old resistors leave 170 V on the blades after 0.1 s | 40 V in the old design, and 34 V is allowed | 24 V, with one relay welded | closed |
| 7 | The clamp diode's heat | On the sheet's greatest figures it loses twice what typical ones say | 124.5 of 125 degC in the heat room, and over the limit on a finer grid | 138 of 150 degC (an estimate), with a diode of 2 A | closed |
| 8 | Loss from all of that | The relays, the second choke and the bleeder take power | 19.2 W lost at full load, 93.5 % on the weighted mean | 20.0 W, 93.2 % | measured |

## Open

| # | Gap | Why it matters | What to do |
|---|---|---|---|
| 1 | Nothing is measured | Every room checks one calculation with another. Both can be wrong in the same way | Build the power stage on a bench. Measure losses, the link, the clamp and the noise, and put the figures beside the rooms' |
| 2 | No protective earth | The box is metal, and the plug in the file has two pins. A fault inside could put mains on the box | A third pin, a bond to the box, and its test current. Then the noise room again, for the earth changes the path |
| 3 | Faults inside (fire) | Standards short and open each part in turn and look for flame. No room does | A room that shorts and opens each power part, and asks whether the fuse melts before the next part |
| 4 | Other provinces (H7, H8) | The trip settings are for BC Hydro. Ontario, Quebec and Alberta ask other times, and Quebec asks an inverter to stay for minutes where BC asks it to leave | A settings table for each utility, and the trip room on each one |
| 5 | Relay in the heat | The relay is rated for air of 85 degC, and the air in the box is at about 81 | One rated for 105 degC is in the catalogue. Its coil needs all of its 12 V when hot |
| 6 | Enclosure | The heat room has a box as a block. There is no drawing, seal, vent, cable entry or mount | A parametric box from the same device file, then the heat room on that |
| 7 | Price | The power parts come to about US$50 at 1,000 pieces. 14 of 69 prices were read from a listing, and the others are estimates or guesses. The control board and the assembly have none | Quotes for the 40 parts that carry the cost |
| 8 | Life | Electrolytic capacitors at about 80 degC. Their sheet says 8,000 hours at 105 | A life room: ripple and heat by the hour over a year |
| 9 | Radio noise above 5 MHz, and radiated | The layout decides there, and no deck knows the layout | Inductances from the routed board into the deck |
| 10 | Links to the utility and the owner (H2, H19), metering | No radio, no display, no meter on the board | Choose the interface, then the board again |
| 11 | The house, the feeder and fleets | The rig has one house with a simple load. Many inverters on one transformer were never tried | A model of a street, with this control code in each inverter |
| 12 | Standards tests | H17 and H18 need an accredited laboratory | Later, and the rooms can say which tests are the risk |

## Why gaps get in

Seven causes came up again and again. Each has a fix that works for the next device too.

1. **The rooms test what the builder thought of.** No room read the requirements, so nothing said that a relay was missing. Fix: `bench/complete.py` has the functions that the class needs, and looks for a part for each.
2. **Figures stand beside the parts, typed by hand.** The filter's 200 nF was a line of text. A changed capacitor would not have changed it. Fix: `family.derive` works them out from the parts.
3. **Rooms know this design by name.** The circuit room looked for `C24`. A new part was an error, or took an old part's figures. Fix: `bench/deck.py` reads what a part is and where it stands. The twin's own rooms are partly moved over.
4. **One author for the device, the rooms and the faults.** The blind spot of one is the blind spot of all. Fix: faults by another model that never sees the rooms, and a second model that judges them blind.
5. **Typical figures where the worst decides.** The clamp diode passed on a typical figure and fails on the sheet's greatest. Fix: the catalogue gives the greatest where the sheet has it.
6. **A pass without an error bar.** The clamp diode passed at 124.5 of 125 degC, and a finer grid gives 125.5. The longest island was 102, 121 or 148 ms, by the seed of the search. Fix: run the room again finer, or with other seeds, and ask for a margin larger than the difference.
7. **A part is checked by itself, and it changes the others.** The relay broke the sensing, the noise filter broke the discharge, the surge part moved the voltage for every distance on the board. Fix: after each change, all rooms run again.
