# The whole stack in Rattle: the map and the order

David's aim, 20 December 2026: the whole chain from the chip to the country written in Rattle and held by PLUGS. That
means real devices, real houses with real thermal properties, houses with several devices in them, then feeders,
cities and the country. This file maps the open-source simulators at each rung and says which of them we ran on pop-os.
Then it gives the order in which to port them, with sizes.

**Where it stands.** The first rung above the device is ported. `home/` is GridLAB-D's house, written again in Rattle
and proved memory-safe. 16 cases match GridLAB-D 5.3.0: five houses over a made-up day, and eleven on Calgary's real
weather (CWEC 2023), four of them a whole year. They cover the sun on eight walls from GridLAB-D's climate module, a
gas furnace, resistance heat, a heat pump and an air conditioner with its latent load. Every switch of the thermostat
falls on the same second, 63,998 of them in a real house's year, the temperatures agree to 1.2e-11 K, and the judge
catches 174 of 174 planted faults ([`home/README.md`](home/README.md)). The house's facts are in data files, and its
code holds none. One house is real, from NRCan's EnerGuide open data. [`homelaw/`](homelaw/) proves over the real
numbers that the closed form solves the house's equations and that the house keeps its heat ledger over any interval
([`home/MATH.md`](home/MATH.md)). In the new two-storey house the sun cuts the year's heating by 39 %. Nine other
tools were installed and run on pop-os, PyPSA-Canada among them. Everything here is on the branch `whole-stack` and
has not been pushed.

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
| PyPSA-Canada (NRCan) | MIT, Crown copyright | Python | 12,143, and data | Canada's provinces as PyPSA networks | Yardstick: its 115 tests pass and its minimal example runs here, offline, in 40 min |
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
| 1 | **The house's heat and thermostat (done)**, its facts in data files, and its mathematics proved | home | GridLAB-D `house_e` | about 1,000 | 1,327, and the proofs | GridLAB-D | done |
| 2 | Real weather and the sun: a CWEC reader, the sun's angles, gains through the windows, cooling, and the heat pump's curves against the outdoor temperature. **Done: 8 Calgary cases match GridLAB-D, three of them a whole year, one a real house from EnerGuide** | home | GridLAB-D climate and the rest of `house_e` | 2,700 | 1,200 | GridLAB-D, with a CWEC file for Calgary | 2 |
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

## The mathematics of each slice

A port starts from the mathematics and the paper, not only from the code. For each slice, this section gives the
equations the port has to solve and the primary sources. Marks: **K** found by us: each DOI resolves on Crossref to
the title and authors shown, and each page loaded. **E** named by a source we found. **?** from memory, not found.
Numbers marked ? are to be read from the source before they go into code or data.

**1. The house by equivalent thermal parameters.** Two nodes, air and mass:
Ca Ta' = Hm (Tm − Ta) − UA (Ta − To) + Qa and Cm Tm' = Hm (Ta − Tm) + Qm. Eliminating Tm gives one equation of
second order whose two rates are real, apart and below zero, and a closed form between events. A thermostat with a
deadband and a wait makes it a hybrid automaton. All of it is in [`home/MATH.md`](home/MATH.md), with what is proved.
Sources (K): Sherman, Adams, Sonderegger 1983, doi:10.1520/STP29457S; Chassin, Schneider, Gerkensmeyer 2008,
doi:10.1109/TDC.2008.4517260; Chassin, Fuller, Djilali 2014, doi:10.1155/2014/492320; Henzinger 1996,
doi:10.1109/LICS.1996.561342; GridLAB-D's pages on `house_e` and on the closed form. (E) Sonderegger 1978, Pratt and
Taylor 1994, named by GridLAB-D's page.

**2. Weather, the sun, windows, heat pumps.** The sun's declination δ and the equation of time from the day of the
year; solar time from clock time, longitude and the equation of time; the hour angle ω. The sun's height from
cos θz = sin φ sin δ + cos φ cos δ cos ω. The angle of the sun on a wall of tilt β and azimuth γ. The light on a wall
is the direct light times cos θ / cos θz, plus the diffuse light by Perez's model, plus the light off the ground. The
window passes it by its SHGC. GridLAB-D's heat pump scales its capacity and its COP by cubic curves in the outdoor
temperature (`house_e.cpp`, about lines 2290–2376). The code says that these constants are not yet documented, so the
port takes them from the code, marked E.
Sources (K): Duffie, Beckman 2013, doi:10.1002/9781118671603; Reda, Andreas 2004, doi:10.1016/j.solener.2003.12.003;
Perez, Ineichen, Seals, Michalsky, Stewart 1990, doi:10.1016/0038-092X(90)90055-H; Perez, Seals, Ineichen, Stewart,
Menicucci 1987, doi:10.1016/S0038-092X(87)80031-2; Cooper 1969, doi:10.1016/0038-092X(69)90047-4; Wilcox, Marion 2008
(TMY3), doi:10.2172/928611; Cutler and others 2013 (heat pumps), doi:10.2172/1067909; CWEC from Environment and
Climate Change Canada. (?) Spencer 1971 and the coefficients of his series, which GridLAB-D's code cites; the EPW
format's own specification.

**3. Equipment in the home.** A water heater as one node, M cp T' = Q − UA (T − Tamb) − ṁ cp (T − Tin), or as two
or more layers with a front between hot and cold water, a tridiagonal system. An EV's state of charge,
SOC' = η P / E, with a taper. PV as P = Prated (G/1000)(1 + γ (Tcell − 25)) η, and a battery's SOC with its limits
and rule of dispatch.
Sources (K): Blonsky, Maguire, McKenna, Cutler and others 2021 (OCHRE), doi:10.1016/j.apenergy.2021.116732; Hendron, Burch,
Barker 2010, doi:10.26868/30680611.2010.TS06B-01-Hendron; Lutz and others 1996, doi:10.2172/451216; Hendron 2008,
doi:10.2172/945987. (E) Burch, Erickson 2004 and Burch, Christensen 2007, cited by OCHRE's code.

**4. Real houses from EnerGuide.** UA from each assembly's area over its effective RSI, with framing in parallel;
natural air changes from the blower door's ACH50 over a factor near 20, or from the leakage area with stack and wind
terms; Ca and Cm from the volume and the mass; Hm from the inside surfaces. EnerGuide's open data gives RSI, ACH50,
floor area and the furnace by postal area, but no window RSI for each house.
Sources (K): Blonsky and others 2021, as above, for the same mapping from HPXML; Hendron 2008, as above; EnerGuide
open data on open.canada.ca. (E) NRCan's ERS Technical Procedures and HOT2000 User Guide, which are not open. (?) The
ASHRAE Handbook of Fundamentals for the leakage-area model.

**5. Sparse LU.** P A Q = L U. Markowitz's pivot keeps fill low. Gilbert and Peierls factor column by column, with a
depth-first search for each column's pattern. KLU first puts the matrix in block triangular form, orders each block
by AMD, then refactors with the same pattern on each Newton step. The complex case is the same with complex numbers.
Sources (K): Davis, Palamadai Natarajan 2010 (KLU), doi:10.1145/1824801.1824814; Gilbert, Peierls 1988,
doi:10.1137/0909058; Markowitz 1957, doi:10.1287/mnsc.3.3.255; Davis 2006, doi:10.1137/1.9780898718881; Duff, Reid
1978, doi:10.1145/355780.355785; Amestoy, Davis, Duff 1996, doi:10.1137/S0895479894278952; Davis, Gilbert,
Larimore, Ng 2004, doi:10.1145/1024074.1024080; Davis, Natarajan 2011, doi:10.1007/978-3-642-22453-9_1.

**6. Unbalanced power flow.** A line's impedances from its geometry by Carson's equations, with the earth's return,
then Kron's reduction of the neutral, Zabc = Zpp − Zpn Znn⁻¹ Znp. Shunt capacitance from the potential coefficients.
Transformers as primitive admittances, including the split-phase transformer. Loads as ZIP. The solution by Newton on
current injections, or OpenDSS's fixed point V = Y⁻¹ I(V), or a backward and forward sweep.
Sources (K): Carson 1926, doi:10.1002/j.1538-7305.1926.tb00122.x; Kersting 2006, doi:10.1201/9781420006162;
Kersting 1991, doi:10.1109/59.119237; Garcia, Pereira, Carneiro, da Costa, Martins 2000, doi:10.1109/59.867133;
Schneider, Fuller 2010 (IEEE 8500), doi:10.1109/TDC.2010.5484225; EPRI's OpenDSS pages. (?) The constants of the
simplified Carson form, 0.0953 and 0.12134 Ω/mi and 7.93402, are from memory: read them from Kersting. (?) Tleis 2008,
named by OpenDSS's code; Kron 1939.

**7. A feeder through time, and inverters by IEEE 1547.** At each step: update the loads and the weather, solve the
power flow, step the controls to a fixed point, advance each device. Volt-var is Q = f(V), piecewise linear through
four points; volt-watt caps P above a voltage; a first-order lag gives the response time.
Sources (K): IEEE Std 1547-2018, doi:10.1109/IEEESTD.2018.8332112; its application guide, IEEE Std 1547.2,
doi:10.1109/IEEESTD.2024.10534228; Kersting 2006, as above. (?) Every default number of the standard, such as the
volt-var points 0.92, 0.98, 1.02, 1.08 pu and ±0.44, the volt-watt points 1.06 and 1.10 pu, and the 5 s response
time, is from memory. The standard's own tables are to be read before any of them goes into a file.

**8. A city of feeders.** No new physics. PNNL's taxonomy groups real feeders by climate, by kind and by size, and
gives a prototypical feeder for each group. A city is a set of them joined at a substation, weighted by its mix of
customers.
Sources (K): Schneider, Chen, Chassin, Pratt, Engel, Thompson 2008, doi:10.2172/1040684; Schneider, Fuller, Tuffner,
Chen 2009, doi:10.2172/1040683; Schneider, Fuller, Chassin 2011, "Evaluating conservation voltage reduction",
doi:10.1109/PES.2011.6039467.

**9. A province's power flow.** P and Q at each bus as sums over the admittance matrix in polar form; Newton on the
mismatches with the Jacobian; the fast decoupled form; the DC approximation P = B θ for flows and PTDFs; the branch's
π model with a tap and a phase shift.
Sources (K): Tinney, Hart 1967, doi:10.1109/TPAS.1967.291823; Stott, Alsac 1974, doi:10.1109/TPAS.1974.293985;
Stott, Jardim, Alsac 2009, doi:10.1109/TPWRS.2009.2021235; Zimmerman, Murillo-Sánchez, Thomas 2011 (MATPOWER),
doi:10.1109/TPWRS.2010.2051168; Thurner and others 2018 (pandapower), doi:10.1109/TPWRS.2018.2829021.

**10. Linear programs and dispatch.** min cᵀx with A x = b and bounds, by the simplex method or a primal-dual
interior point. PyPSA's linear optimal power flow: balance at each bus, flows by angle or by Kirchhoff's voltage law
on cycles, limits on lines and generators, storage carried from hour to hour, capacities as variables with their
annual cost. The duals of the balance rows are the prices.
Sources (K): Brown, Hörsch, Schlachtberger 2018 (PyPSA), doi:10.5334/jors.188; Huangfu, Hall 2018 (HiGHS),
doi:10.1007/s12532-017-0130-5; Wright 1997, chapter 2, doi:10.1137/1.9781611971453.ch2. (?) Dantzig 1963;
Vanderbei; Karmarkar 1984.

**11. Frequency after a trip.** The swing equation, 2H/f0 · d(Δf)/dt = Pm − Pe − D Δf, with the system's inertia
the sum of each machine's; governors as droop with lags. The low-order model of Anderson and Mirheydar gives the
first fall, the nadir and the settled frequency, −ΔP / (D + 1/R).
Sources (K): Anderson, Mirheydar 1990, doi:10.1109/59.65898; Anderson, Fouad 2002, doi:10.1109/9780470545577;
Kundur 2007, a handbook chapter, doi:10.1201/9781420009248.sec2; Cui and others 2018 (ANDES),
doi:10.1109/NAPS.2018.8600596. (?) The transfer function and the nadir's closed form as written in the notes are from
memory: read them from Anderson and Mirheydar. (?) Kundur's 1994 book, which Crossref doesn't list.

**12. The circuit's transient solver.** Modified nodal analysis, [G B; C D][v; i] = [i; e], with a stamp for each
part. Companion models for each step: backward Euler, the trapezoid and Gear's second order. Newton on each step,
with SPICE's limit on a diode's voltage. The step size from the local truncation error. Diodes, and MOSFETs from
Shichman and Hodges to VDMOS.
Sources (K): Ho, Ruehli, Brennan 1975, doi:10.1109/TCS.1975.1084079; Gear 1971, doi:10.1109/TCT.1971.1083221;
Shichman, Hodges 1968, doi:10.1109/JSSC.1968.1049902; Gummel, Poon 1970, doi:10.1002/j.1538-7305.1970.tb01803.x;
Brenan, Campbell, Petzold 1995, doi:10.1137/1.9781611971224; Nagel 1975 and Nagel, Pederson 1973, Berkeley's
technical reports ERL M520 and M382. (?) The SPICE Book; ngspice's manual for VDMOS.

**13. The Cortex-M4.** No continuous mathematics: a machine with registers, flags, a fetch and a decode of Thumb-2,
the pseudocode of each instruction, and exceptions with the stack.
Sources (K): Reid 2016, doi:10.1109/FMCAD.2016.7886675; Reid 2017, doi:10.1145/3133912; Armstrong and others 2019,
doi:10.1145/3290384. (E) Arm's ARMv7-M Architecture Reference Manual, DDI 0403, and the Cortex-M4 Technical Reference
Manual, DDI 0439: Arm's own pages refused us, so we haven't read them from Arm.

**14. Motors, cells and heat paths.** The induction machine in dq form, with flux linkages and torque; a cell as its
open-circuit voltage less a resistance and RC pairs; heat paths as nodes with conductances, convection and linearized
radiation.
Sources (K): Krause, Wasynczuk, Sudhoff 2002, doi:10.1109/9780470544167; Chen, Rincón-Mora 2006,
doi:10.1109/TEC.2006.874229; Tremblay, Dessaint, Dekkiche 2007, doi:10.1109/VPPC.2007.4544139; Mattsson, Elmqvist,
Otter 1998, doi:10.1016/S0967-0661(98)00047-1; Fritzson 2014, doi:10.1002/9781118989166; Tiller 2001,
doi:10.1007/978-1-4615-1561-6.

**15. An equation language.** Parts state their equations, and a connection makes potentials equal and flows sum to
zero, which is Kirchhoff's law in every domain. The compiler matches equations to unknowns, sorts them into blocks by
Tarjan's algorithm, and reduces the index by Pantelides' method and dummy derivatives.
Sources (K): Pantelides 1988, doi:10.1137/0909014; Mattsson, Söderlind 1993, doi:10.1137/0914043; Tarjan 1972,
doi:10.1137/0201010; Duff, Reid 1978, as above; Brenan, Campbell, Petzold 1995, as above; the Modelica Language
Specification 3.6. (?) Elmqvist 1978; Cellier, Kofman 2006.

**Proof, across the slices.** McConnell, Mehlhorn, Näher, Schweitzer 2011, "Certifying algorithms",
doi:10.1016/j.cosrev.2010.09.009: a judge that checks an answer can be much smaller than the program that found it.
That is the reason the proofs go into the laws that judge each rung: the heat ledger of a house today, then Kirchhoff's
current law at each bus of a feeder and the power balance of a province.
