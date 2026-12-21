# The whole stack in Rattle: the map and the order

David's aim, 20 December 2026: the whole chain from the chip to the country written in Rattle and held by PLUGS. That
means real devices, real houses with real thermal properties, houses with several devices in them, then feeders,
cities and the country. This file maps the open-source simulators at each rung and says which of them we ran on pop-os.
Then it gives the order in which to port them, with sizes.

**Where it stands.** The first rung above the device is ported. `home/` is GridLAB-D's house, written again in Rattle
and proved memory-safe. Five houses match GridLAB-D 5.3.0 to 5e-12 K over a day, with every furnace switch on the same
second, and the judge catches 34 of 34 planted faults ([`home/README.md`](home/README.md)). Eight other tools were
installed and run on pop-os. Everything here is on the branch `whole-stack` and has not been pushed.

Marks: **K** read or run by us, **E** our estimate. Sizes are lines of code as `cloc` counts them, without comments,
blanks, tests or data. Figures for single files, and all Modelica figures, are lines that aren't blank.

## How a port is checked

Each port follows the pattern the twin uses for ngspice. Rattle writes the original tool's input, the tool runs
outside, and Rattle judges its answer against the port's. The limits are committed before the first comparison and
are never widened. Then faults are planted in the port, one at a time, to show that the judge sees them. Once the two
agree, the original tool stays as the yardstick, and the next slice is checked the same way.

The physics stays unproved floating point, as in the twin. Proof goes where it pays: in the law that judges each rung.
That means the heat balance of a house, Kirchhoff's current law at each bus of a feeder, and the power balance of a
province. A proved crate checks the law, as the crate `circuit` checks the heat room today.

## Licences: what binds a port

Kirchhoff is under Apache-2.0. As we read the licences:

- **May be ported**, with the original's notice kept in `NOTICE`: BSD, MIT and Battelle's licence. This covers
  GridLAB-D, OpenDSS, pandapower, PyPSA, MATPOWER's code, OCHRE, the Modelica Standard Library, Modelica Buildings,
  Renode and most of ngspice. EnergyPlus also allows it, but a derived work may not use the name EnergyPlus.
- **Run outside only, never ported:** GPL, AGPL and LGPL code. This covers Xyce, Qucs-S, ESP-r, ANDES, richardsonpy,
  OpenModelica's compiler, QEMU and tlib, and the KLU, numparam and XSPICE parts of ngspice. A port would put Kirchhoff
  under their licence. Running them and reading their output binds nothing. When we write a method again that one of
  them also has, we read the published paper or manual, not their code.
- **Data has its own terms.** MATPOWER's case files are not under its BSD licence. CWEC weather and EnerGuide's open
  data are under the Open Government Licence – Canada. CODERS needs a key, and we found no licence.

## The map

### Circuit (below the device)

| Tool | Licence | Language | Size | What Kirchhoff needs from it | Do |
|---|---|---|---|---|---|
| ngspice 44 | Modified BSD; KLU, numparam LGPL; XSPICE tables GPLv2+ | C | 581,000 in all. The parts we would use: the matrix 4,620, integration 1,383, analyses 16,201, and R, C, L, diode, VDMOS, switch and sources 18,451. About 41,000 | Transient solution of the power stage: what the twin's circuit room asks for now | Stays the yardstick. Later, write the transient solver again in Rattle from the BSD parts |
| Xyce | GPLv3 | C++ | 1,150,000 | A second opinion on hard decks | Run outside, if ever |
| Qucs-S | GPLv2 | C++ | 86,000, a front end to ngspice and others | Nothing | Leave it |

### Chip and firmware

| Tool | Licence | Language | Size | What Kirchhoff needs from it | Do |
|---|---|---|---|---|---|
| Renode 1.17.1 | MIT | C# | 23,000, and 522,000 in its emulation core and models of peripherals | A second emulator of the STM32G431, for open gap 13 in [`GAPS.md`](GAPS.md). It has no G4 platform (K). Its closest are the stm32f4, which is a Cortex-M4, and the stm32g0 | Run outside, with a G431 platform file that we write |
| tlib (Renode's processor core, from QEMU) | LGPL-2.1 | C | 427,000 | Nothing directly | Run inside Renode only |

The twin's own chip model in [`chip/`](chip/README.md) is already Rattle, and it is our own reading of ST's and Arm's
documents. Renode is the independent check that the README asks for.

### Device physics and heat

| Tool | Licence | Language | Size | What Kirchhoff needs from it | Do |
|---|---|---|---|---|---|
| Modelica Standard Library 4.2 (dev) | BSD-3 | Modelica | 314,000 lines of `.mo`, much of it documentation. Machines 18,739, Analog 15,485, Batteries 2,177, HeatTransfer 2,788 | Equations of motors (the motor in a house, closed gap 19), battery cells, heat paths | Port the components we need, one at a time |
| Modelica Buildings 15.0 | BSD-style (Modelica Association, IBPSA, Berkeley Lab) | Modelica | 772,000 lines of `.mo`. ThermalZones 50,393, HeatPumps 22,660 | Heat pumps and zones in more detail than GridLAB-D | Port selected parts later |
| OpenModelica 1.27.1 | AGPL-3 or OSMC-PL; the runtime under its own licence | C, C++, MetaModelica | 373,000, without the code it carries from others | The yardstick for any equation port, and for an equation language of our own | Run outside |

### Home

| Tool | Licence | Language | Size | What Kirchhoff needs from it | Do |
|---|---|---|---|---|---|
| GridLAB-D 5.3 (PNNL) | Battelle, BSD-style | C++ | 182,000. Residential 16,665 (`house_e` 3,598), climate 3,243 | The house by equivalent thermal parameters, the thermostat, heat pumps, water heater, end uses, solar angles | **Ported: the house's heat and thermostat.** The rest next |
| GridLAB-D 4.3 (Arras Energy, LF Energy) | BSD-3 | C++ | 183,000 | Newer fixes to the same models | Read beside 5.3 |
| OCHRE (NREL) | BSD-3 | Python | 9,397. Equipment 3,088, models 1,599 | Heat pumps, water heaters, EV, PV and battery, written plainly | Port the equipment |
| EnergyPlus 26.2 | BSD-style, with a clause on the name | C++ | 602,000 | A second opinion on a house's walls and windows, with conduction through each layer | Run outside on a few houses |
| ESP-r | GPL-2 | Fortran 77 | 549,000 | Canada's own building simulator | Run outside, if ever |

### Feeder

| Tool | Licence | Language | Size | What Kirchhoff needs from it | Do |
|---|---|---|---|---|---|
| OpenDSS (DSS C-API) | BSD-3 (EPRI and DSS-Extensions); KLU LGPL | Free Pascal | 119,000. Solution and Y matrix 4,134, lines, their codes, geometry and constants 3,998, transformer 1,836, load 2,006, inverter control 3,098 | Unbalanced three-phase power flow, lines from their geometry, split-phase transformers, inverter volt-var. The IEEE test feeders | Port the method. Its IEEE feeders are the first yardstick |
| GridLAB-D powerflow | Battelle | C++ | 62,000. Newton–Raphson 5,265 | Houses and the power flow in one run. PNNL's 23 taxonomy feeders, each standing for a group of real North American feeders | Second yardstick, for houses on a feeder |
| PowerModelsDistribution.jl | BSD-3 (LANL) | Julia | 26,000 | Optimal power flow on a feeder | Later, if needed |
| pandapower 3.5 | BSD-3 | Python | 76,000 | Low-voltage networks of homes (the Kerber networks) | Yardstick for the street |

### City and country

| Tool | Licence | Language | Size | What Kirchhoff needs from it | Do |
|---|---|---|---|---|---|
| PyPSA 1.2 | MIT | Python | 24,459. Optimization 5,883 | Linear optimal dispatch and capacity planning | Port the formulation. A linear solver in Rattle |
| PyPSA-Canada (NRCan) | MIT, Crown copyright | Python | 12,143, and data | Canada's provinces as PyPSA networks | Yardstick, once it runs here |
| COPPER (UVic SESIT) | MIT, as its page says; we didn't find its repository to clone | Python, Pyomo | not measured | Canada's capacity expansion by province | Read for the method |
| PyPSA-Eur | MIT for code; CC-BY, CC-BY-SA and CC0 for data | Python | 35,298 | The workflow pattern only | Leave it |
| pandapower (above), MATPOWER | BSD-3; MATPOWER's cases on other terms | Python, MATLAB | pandapower's Newton 4,876 | AC power flow, IEEE cases 14 to 118 | Port the method |
| ANDES 2.0 | GPL-3 | Python | 29,075. Models 12,852 | Frequency after a trip: swing equations, governors | Run outside. Write it again from Kundur's book |

### Data the rungs need

| Data | Terms | What for |
|---|---|---|
| CWEC 2023 weather files (NRCan) | OGL-Canada | Real hours of cold and sun for each city |
| EnerGuide open data, 2007 to 2026 (NRCan) | OGL-Canada | Real houses: R-values, air tightness, floor area, heating, by postal area. The `.h2k` house files are not open |
| PNNL taxonomy feeders (in GridLAB-D) | Battelle | 23 feeders, each standing for a group of real North American feeders, by climate and voltage |
| IEEE test feeders 4, 13, 34, 37, 123 (in OpenDSS's tests) | BSD-3 | The feeder port's first cases |
| Load shapes: LoadProfileGenerator (MIT), CREST (terms not clear), richardsonpy (GPL-3) | as shown | What people switch on, minute by minute |

## What ran on pop-os

Everything is in `~/projects/stack-tools`: a Python environment, user-space binaries and Docker images. Nothing went in
with `sudo`. The runs are in `~/projects/stack-tools/runs/`, one folder for each, with its script and output.

| Tool | Case | Figure (K) | Time |
|---|---|---|---|
| GridLAB-D 5.3.0 | Five houses, a day each | Matches the Rattle port, above | under 1 s each |
| OpenDSS | IEEE 13-bus feeder | Losses 112.4 kW. Voltage 0.961 to 1.056 per unit. 3,567 kW and 1,736 kvar at the substation | 0.01 s |
| pandapower 3.5.6 | IEEE 14-bus; a Kerber village network on cable | Losses 13.39 MW. Lowest voltage on the street 0.972 per unit | 8.6 s |
| PyPSA 1.2.4 with HiGHS | Three buses, one line at its limit | Dispatch 100 and 50 MW. Prices 10, 50 and 50 per MWh | 6.2 s |
| ANDES 2.0.0 | Kundur's two areas, a line trips at 2 s | Frequency 59.9992 to 60.396 Hz over 20 s | 44 s |
| OpenModelica 1.27.1 | Two masses in heat; Chua's circuit | 336.33 and 309.97 K at the end | 10.5 s |
| EnergyPlus 26.2.0 | One zone with no heating or cooling, a typical Chicago year | The zone's air 13.39 °C on the mean, −12.45 to 34.57. Outdoors 9.99 °C | 5.5 s |
| Renode 1.17.1 | STM32F4 Discovery boots Contiki | Boots in 52 ms of virtual time | 85 s |
| ngspice 44.2 | RC step | 0.632119 V at 1 ms, where e⁻¹ gives 0.632121 | 1.4 s |

These are smoke runs. Each says that the tool works here and gives a figure that we can repeat. None checks a port yet,
except GridLAB-D's.

## The order

The ladder first: home, feeder, city, country. Then the rungs below the device, where ngspice and our own chip model
already stand. Each slice ends as the first one did: a crate, a judge with its limits committed first, the original
tool beside it, planted faults, and a README with the figures.

Estimates (E): one line of Rattle for each 1.5 to 2 lines of the source that matter, and a judge about as large as the
port. The first slice read about 1,000 lines of GridLAB-D and came to 652 lines of port and 675 of judge.

| # | Slice | Rung | Read from | Source lines | Rattle lines (E) | Yardstick | Sessions (E) |
|---|---|---|---|---|---|---|---|
| 1 | **The house's heat and thermostat (done)** | home | GridLAB-D `house_e` | about 1,000 | 1,327 | GridLAB-D | done |
| 2 | Real weather and the sun: a CWEC reader, the sun's angles, gains through the windows, cooling, and the heat pump's curves against the outdoor temperature | home | GridLAB-D climate and the rest of `house_e` | 2,700 | 1,200 | GridLAB-D, with a CWEC file for Calgary | 2 |
| 3 | Equipment: heat pump with backup, water heater, EV charger, PV and battery | home | OCHRE equipment; GridLAB-D's water heater | 4,700 | 2,000 | OCHRE and GridLAB-D | 2–3 |
| 4 | Real houses: EnerGuide records turned into houses, and the micro-inverter in the house on stage 6's branch circuits | home | EnerGuide's data dictionary; the twin | | 800 | EnergyPlus on two houses | 2 |
| 5 | Sparse LU, real and complex | shared | The published method, and ngspice's BSD matrix code | 4,620 | 900 | Dense LU, and planted faults | 1–2 |
| 6 | Unbalanced power flow: lines from their geometry (Carson, Kron), transformers including split-phase, loads by voltage, capacitors, regulators | feeder | OpenDSS; GridLAB-D's Newton | 12,000 | 3,500 | OpenDSS on IEEE 4, 13, 34, 37 and 123 | 4–6 |
| 7 | Houses on a feeder through a day, and inverters with volt-var and volt-watt (IEEE 1547) | feeder | GridLAB-D's houses on powerflow; OpenDSS's inverter and regulator controls | 6,000 | 2,000 | GridLAB-D on a taxonomy feeder with houses | 3–4 |
| 8 | A city: a substation of taxonomy feeders with thousands of homes, and stage 8's fleet events on it | city | PNNL's taxonomy feeders | | 1,000 | The sum rules; GridLAB-D on one feeder | 2 |
| 9 | AC and DC power flow of a province | country | pandapower's Newton; MATPOWER | 3,000 | 1,200 | pandapower, IEEE cases 14 to 118 | 1–2 |
| 10 | A linear solver, and optimal dispatch and planning | country | Simplex or interior point from the published method; PyPSA's formulation | 6,000 | 3,000 | PyPSA with HiGHS, then PyPSA-Canada | 4–6 |
| 11 | Frequency after a trip: swing equations, governors, the fleet's trips of stage 9 | country | Kundur's *Power System Stability and Control* | | 1,500 | ANDES, run outside | 2–3 |
| 12 | The circuit's transient solver: R, L, C, coupled coils, diodes, VDMOS, switches, sources; trapezoidal and Gear steps | circuit | ngspice's BSD parts | 41,000 | 5,000 | ngspice, on the twin's own decks | 6–10 |
| 13 | Renode as the second emulator of the G431 | chip | Renode's STM32 models; ST's reference manual RM0440 | | 300 lines of platform file, outside Rattle | Renode against `chip/` | 1–2 |
| 14 | Motors, cells and heat paths | device | The Modelica Standard Library | 24,000 of `.mo` | 2,500 | OpenModelica | 3–4 |
| 15 | An equation language: parts that state their equations, joined at their ports and solved as one system | all | The Modelica specification | | not known | OpenModelica | many |

Slices 2 to 14 come to about 25,000 lines of Rattle and 33 to 48 sessions (E). Slice 5 serves both slice 6 and
slice 12. Slice 13 can run at any time, and it closes a gap that the twin has had open since it began.

**How each slice meets the Bench.** Stage 6 has the house's branch circuits but no heat. Slices 2 to 4 give it the
heating load from physics. Stage 7 adds up voltage rises with one formula on one leg. Slices 6 and 7 replace that with
a whole feeder. Stage 8 rolls a city into one load, and slice 8 builds it from feeders. Stage 9 counts trips against
drawn events, and slice 11 gives the events their dynamics. Stage 10's energy needs slice 10 to say what the fleet
displaces. The kirchhoff-audit's ladder said: "Home: a paper and no code. Feeder, region, country: nothing runs." Home
runs now.

**Where Rattle is short.** It can't start a process, so each yardstick runs from a small Python runner, as ngspice
does. It has no FFT, and no library for sparse matrices or linear programs: slices 5 and 10 write them. Every source
here is in floating point, and Rattle's `.rs` dialect allows NaN, so each judge has to refuse NaN itself.
