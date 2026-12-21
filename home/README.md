# The home

The `home` crate is a house that holds devices. It is the first rung above the device, and the first piece of the
whole stack that is ported into Rattle from an open-source simulator. [`../STACK.md`](../STACK.md) has the map and the
order of the rest.

It ports the house of GridLAB-D's residential module (`house_e`, PNNL, version 5.3.0), by GridLAB-D's method of
equivalent thermal parameters (ETP). A house is built from its real properties: floor area, storeys, R-values of the
roof, walls, floor, windows and doors, air changes, and mass. From these come four figures: the conductance to the
outdoors, the air's heat capacity, the mass's heat capacity, and the conductance between air and mass. Between two
moments when nothing but the temperatures changes, the air and the mass have an exact solution. The devices' power
becomes heat in the house, and a furnace runs under a thermostat with a deadband and a wait after each switch.

**Nothing here was measured on a real house.** The houses are guesses at real ones, marked `?` in their files, beside
GridLAB-D's own default house. The check says that the port does what GridLAB-D does. It doesn't say that GridLAB-D's
house is right.

## Code holds methods, files hold facts

The code holds no figure of a house, a weather or a test, as `DATA-MODEL.md` asks. Each lives in one file, each
figure written `[value with its unit, mark, source]`:

| File | What it holds |
|---|---|
| `places/houses/gridlabd-default.json` | GridLAB-D 5.3.0's default house, each figure with the line of `house_e.cpp` it comes from |
| `places/houses/bungalow-1960.json`, `new-two-storey.json` | Our two guessed houses. Each names the default under `like` and gives only what differs |
| `places/houses/gridlabd-default-furnished.json`, `gridlabd-default-resistance.json` | The default house with the check's appliances, and with resistance heat |
| `catalogue/parts/fridge-150W.json` and two more | The appliances, as part types |
| `conditions/weather/made-up-cold-day.json` | The made-up cold day, as a weather series |
| `conditions/weather/calgary-cwec-2023.json` | Calgary's typical year, CWEC 2023: the EPW file it names, by path and sha256, and where it came from |
| `stations/home-gridlabd.json` | The station: its cases, its limits and why each is what it is, its finding ids, its planted faults, and its solver settings |
| `homecheck/literals.json` | The numbers the code may share with the data, each with the reason it is method |

A house file may give a figure in any units: `30 h ft2 degF/BtuGLD`, `3.52 m2 K/W`, or a window's U-value in
`BtuGLD/(h ft2 degF)`, which the reader turns into an RSI. A figure in the wrong kind of unit, such as a length where
an area belongs, is refused. `BtuGLD` is GridLAB-D's Btu, 3,412 to a kilowatt-hour, 4 parts in 100,000 more than the
international table's, and a check to a part in a billion has to know which one a figure is in.

`homecheck literals` reads every number in the files a station's cases rest on and every number in the code of `home`
and `homecheck`, and refuses a number that is in both, unless `homecheck/literals.json` lists it for that source file,
with its reason, such as 86,400 seconds in a day. Whole numbers up to 10 are let through, since they count and index
things in any code. With 5 limits and figures planted in a copy of the code, it refused all 5. `home/run.py` runs it
before any case.

## What came out

All eight cases pass against GridLAB-D, run on 20 December 2026 with the proved build of `homecheck`, after the move
to the data files. The port and GridLAB-D agree to rounding. The first five run a made-up day; the last three run
Calgary's typical year.

| Case | Four figures apart | Air and mass apart, at worst over 1,440 minutes | Heating switches, here and in GridLAB-D | Furthest switch | Heat in the day |
|---|---|---|---|---|---|
| 1960s bungalow, floating | 4.9e-16 | 5.4e-13 K | 0 and 0 | | |
| 1960s bungalow, gas furnace | 4.9e-16 | 4.8e-12 K | 499 and 499 | 0 s | 525.86 MJ in both |
| New two-storey, gas furnace | 4.1e-16 | 1.9e-12 K | 198 and 198 | 0 s | 324.31 MJ in both |
| GridLAB-D's default house, floating | 3.5e-16 | 1.0e-12 K | 0 and 0 | | |
| GridLAB-D's default house, resistance heat | 3.5e-16 | 2.0e-12 K | 264 and 264 | 0 s | 697.85 MJ in both |

On Calgary's real weather, from the CWEC 2023 typical year (Environment and Climate Change Canada), read hour by hour
from its EPW file:

| Case | Four figures apart | Air and mass apart, at worst | Records | Heating switches, here and in GridLAB-D | Furthest switch | Heat |
|---|---|---|---|---|---|---|
| 1960s bungalow, floating, 15 to 21 January | 4.9e-16 | 6.2e-13 K | 10,080 | 0 and 0 | | |
| 1960s bungalow, gas furnace, 15 to 21 January | 4.9e-16 | 7.2e-12 K | 10,080 | 3,306 and 3,306 | 0 s | 3,535.53 MJ in both |
| New two-storey, gas furnace, the whole year | 4.1e-16 | 8.3e-12 K | 525,600 | 36,220 and 36,220 | 0 s | 57,663.01 MJ in both |

The year case ran in about 10 minutes. GridLAB-D's 100 MB record of it isn't committed; `home/run.py` writes it
again.

**A finding from the year.** The first run of the year failed: records went missing near 26,794,260 s, the air was
1.1 K apart, and GridLAB-D switched 36,224 times to our 36,220. GridLAB-D keeps local time, and the deck had asked
for `MST+7MDT`, so its clock skipped an hour in March and repeated one in November. CWEC's hours are standard time
all year. The station now gives the clock's zone as `MST7`, with no daylight time, and the year passes. The zone is a
fact of the test, so it is in the station file, not in the code.

The default house's two cases changed when its figures moved to `places/houses/gridlabd-default.json`. Before, they
used R-1.67 windows and RSI values rounded to six places. Now they use GridLAB-D's own defaults exactly: two panes of
low-e glass in a thermal-break frame, U 0.47 Btu/(h ft² °F), and R-values of 30, 19, 22 and 5. So the resistance case
switches 264 times, not 259.

The limits were set and committed before the first comparison ran (`kirchhoff@ff19112` after the rebase): the four
figures within a part in a billion, a floating house within a microkelvin, a controlled house within 0.01 K, each
switch within 2 s, and the day's heat within 0.1 %. They are now in `stations/home-gridlabd.json`, with the reason
for each.

**Planted faults.** `homecheck planted` changes one thing in the port's copy of a case, as the station's `faults`
list says, such as the air-to-mass conductance by 0.1 %, the air's capacity by 0.1 %, one device's heat by 1 %, the
outdoors by 0.01 K, the thermostat's band by 1 % or its wait by one second. The judge caught all 55 faults that changed
the port's answer, in the eight cases.
In two of them the thermostat never waits, since its cycles are longer than 120 s, so a longer wait changed nothing
there. Those two are counted apart, as inert.

## How to run it

```
docker build -t kirchhoff/gridlabd:5.3.0 home/gridlabd     # once: PNNL's release, checked by its sha256
bazel build //homecheck
python3 home/run.py --planted                              # literals, then every case: deck, GridLAB-D, judge, faults
```

`homecheck deck STATION CASE OUT` writes the case as GridLAB-D's model, and `homecheck judge STATION CASE OUT` runs the
case in Rattle and judges GridLAB-D's answer. Each verdict lists the files it rests on. `home/run.py` only moves files and starts programs, since Rattle can't start a process. This is
the twin's pattern with ngspice. GridLAB-D runs in an Ubuntu 24.04 container, since PNNL's build needs a newer C
library than Pop!_OS 22.04 has.

## The files

| File | What it holds |
|---|---|
| `src/house.rs` | Properties to the four figures: GridLAB-D's method, with no figure of its own |
| `src/etp.rs` | The two temperatures' exact course, and when the air reaches a temperature |
| `src/run.rs` | A house through time: devices, heating, thermostat, on GridLAB-D's whole-second clock |
| `src/gld.rs` | GridLAB-D's units as it counts them. Its Btu is 1/3,412 of a kilowatt-hour |
| `gridlabd/Dockerfile` | GridLAB-D 5.3.0 from PNNL's GitHub release |
| `../homecheck/` | The adapter: the readers of the data files, the deck, the judge, the planted faults and the literals check |
| `MATH.md` | The mathematics of the house, what is proved, and the papers behind it |
| `../homelaw/` | The proofs: the closed form solves the house's equations over the reals, and the heat ledger holds over any interval |

Units are SI inside.

## What is not ported yet

- Heat pumps, with GridLAB-D's curves of capacity and efficiency against the outdoor temperature, and auxiliary heat.
- Cooling, humidity and the latent load.
- Solar gain through the windows. The EPW reader already reads the sun's global, direct and diffuse light. The sun's
  angles and the light on each wall are next, from GridLAB-D's `climate/solar_angles.cpp`. GridLAB-D 5.3 reads TMY2
  and TMY3 files, not EPW, so the check will hand it the same hours as a TMY3 file.
- GridLAB-D's own end uses and their daily shapes: water heater, refrigerator, lights, plugs, dryer, range, EV charger.
- The fan, the panel's breakers, and power that depends on the voltage.
- GridLAB-D's defaults for R-values by level of thermal integrity, and its window tables.

## What is proved

[`MATH.md`](MATH.md) sets the mathematics out. The crate `homelaw` proves, with no axiom, that the closed form solves
both of the house's equations over the real numbers, that both of its rates are real, apart and below zero, and that
over any interval the heat the house stores changes by the heat put in less UA times the integral of Ta − To. The
floating-point code is checked against GridLAB-D, not proved: `MATH.md` says what blocks that.

## Licence

GridLAB-D is under Battelle's licence, which allows a port and asks that its notice be kept. The notice is in
[`../NOTICE`](../NOTICE), and the licence in [`GRIDLABD-LICENSE`](GRIDLABD-LICENSE). The equations were read from
`residential/house_e.cpp` and written again in Rattle. No code was copied. Calgary's weather is CWEC 2023, under the
Open Government Licence – Canada, with its attribution in `NOTICE`.
