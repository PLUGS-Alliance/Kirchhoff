# The home

The `home` crate is a house that holds devices. It is the first rung above the device, and the first piece of the
whole stack that is ported into Rattle from an open-source simulator. [`../STACK.md`](../STACK.md) has the map and the
order of the rest.

It ports the house of GridLAB-D's residential module (`house_e`, PNNL, version 5.3.0), by GridLAB-D's method of
equivalent thermal parameters (ETP). A house is built from its real properties: floor area, storeys, R-values of the
roof, walls, floor, windows and doors, air changes, and mass. From these come four figures: the conductance to the
outdoors, the air's heat capacity, the mass's heat capacity, and the conductance between air and mass. Between two
moments when nothing but the temperatures changes, the air and the mass have an exact solution. The devices' power
becomes heat in the house. A furnace, resistance heat or a heat pump heats it, and an air conditioner cools it, under
a thermostat with three modes, a deadband and a wait after each switch. The sun comes in through the windows, worked
out hour by hour from a typical year's light by GridLAB-D's climate module, which is ported too.

**One house here is a real one**, from EnerGuide's record of it. The others are guesses at real ones, marked `?` in
their files, beside GridLAB-D's own default house. The check says that the port does what GridLAB-D does. It doesn't say that GridLAB-D's
house is right.

## Code holds methods, files hold facts

The code holds no figure of a house, a weather or a test, as `DATA-MODEL.md` asks. Each lives in one file, each
figure written `[value with its unit, mark, source]`:

| File | What it holds |
|---|---|
| `places/houses/gridlabd-default.json` | GridLAB-D 5.3.0's default house, each figure with the line of `house_e.cpp` it comes from |
| `places/houses/bungalow-1960.json`, `new-two-storey.json` | Our two guessed houses. Each names the default under `like` and gives only what differs |
| `places/houses/gridlabd-default-furnished.json`, `gridlabd-default-resistance.json` | The default house with the check's appliances, and with resistance heat |
| `places/houses/energuide-calgary-1979-two-storey.json` | A real Calgary house, from one row of EnerGuide's open data, each figure marked with the field it comes from |
| `places/houses/new-two-storey-heat-pump.json` | The new two-storey house with a three-ton heat pump, an air conditioner and a fan in place of its furnace |
| `catalogue/parts/fridge-150W.json` and two more | The appliances, as part types |
| `catalogue/parts/hvac-curves-gridlabd-default.json` | GridLAB-D's curves of a heat pump's and an air conditioner's capacity and COP against the outdoor temperature, and its latent load |
| `conditions/weather/made-up-cold-day.json` | The made-up cold day, as a weather series |
| `conditions/weather/calgary-cwec-2023.json` | Calgary's typical year, CWEC 2023: the EPW file it names, by path and sha256, and where it came from |
| `stations/home-gridlabd.json` | The station: its cases, its limits and why each is what it is, its finding ids, its planted faults, its solver settings, and how GridLAB-D reads a TMY3 year |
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

All 16 cases pass against GridLAB-D, run on 21 December 2026. The port and GridLAB-D agree to rounding. The first five
run a made-up day. The next three run Calgary's typical year with no sun, as slice 1 did. The last eight add the sun:
three of them a heat pump and an air conditioner, and one a real house from EnerGuide.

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

With the sun through the windows, from the same year, laid on GridLAB-D's clock as its climate module lays a TMY3
file:

| Case | Air and mass apart, at worst | Sun's heat apart, of GridLAB-D's peak | Switches, here and in GridLAB-D | Heat |
|---|---|---|---|---|
| 1960s bungalow, floating, 15 to 21 March | 8.7e-13 K | 1.6e-12 W of 1,853 W | 0 and 0 | |
| 1960s bungalow, gas furnace, 15 to 21 March | 2.0e-12 K | 1.6e-12 W of 1,853 W | 1,580 and 1,580, 0 s apart | 1,667.06 MJ in both |
| GridLAB-D's default house, floating, 10 to 16 July | 2.0e-12 K | 1.4e-12 W of 3,970 W | 0 and 0 | |
| New two-storey, gas furnace, the whole year | 6.4e-12 K | 5.5e-12 W of 5,754 W | 21,556 and 21,556, 0 s apart | 35,443.79 MJ in both |

The sun cuts the new two-storey house's heating for the year from 57,663 MJ to 35,444 MJ, by 39 %. That house is a
guess, with 15 % of its walls in glass.

With a heat pump that heats and an air conditioner that cools, by GridLAB-D's default curves, a three-ton machine and
a half-horsepower fan, in the same house:

| Case | Air and mass apart | Mode changes, here and in GridLAB-D | Heat given | Heat taken | Drawn while heating | Drawn while cooling |
|---|---|---|---|---|---|---|
| 15 to 21 January | 3.9e-12 K | 273 and 273, 0 s apart | 1,607.99 MJ | 0 | 1,102.96 MJ | 0 |
| 10 to 16 July | 1.6e-12 K | 478 and 478, 0 s apart | 5.30 MJ | 1,058.79 MJ | 2.12 MJ | 339.88 MJ |
| The whole year | 5.7e-12 K | 17,333 and 17,333, 0 s apart | 35,976.36 MJ | 17,303.24 MJ | 23,197.10 MJ | 5,401.91 MJ |

Each figure is the same in both to the digits shown, and the draws agree to a part in 10^14.

**A real house.** `places/houses/energuide-calgary-1979-two-storey.json` is a detached two-storey Calgary house built
in 1979, from one row of NRCan's EnerGuide open data, as evaluated on 1 February 2026 before a retrofit. Its floor
area, volume, storeys, the RSI of its ceiling, walls and foundation, its doors and its furnace are the record's. The
record gives no window area, window U-value or natural air change, so the window's RSI (0.49) and the air change
(0.58 an hour) are worked out from the record's own heat losses over CWEC's degree-time. Over Calgary's year with the
sun, the port and GridLAB-D agree:

| Case | Air and mass apart | Switches, here and in GridLAB-D | Heat |
|---|---|---|---|
| EnerGuide's 1979 two-storey, gas furnace, the whole year | 1.2e-11 K | 63,998 and 63,998, 0 s apart | 97,584.46 MJ in both |

EnerGuide's own model of the house, HOT2000, burns 121,978 MJ of gas for space heat at a seasonal efficiency of
66.3 %, which is 80,871 MJ of heat. GridLAB-D's house asks 21 % more. Of that, 9 % is the box: GridLAB-D's geometry
gives the house a larger roof and more wall than the record's, so it loses 279.7 W/K where the record's losses come
to 256.9 W/K. The rest is likely the gains, the basement, which HOT2000 holds at 19 °C and this house holds at 21 °C,
and HOT2000's own weather. The year's heat comes within 0.002 % of the gas times the furnace's steady-state
efficiency, 80 %. That is chance, not a check.

**A finding from the heat pump's year.** GridLAB-D's default heat pump, with no backup heat, can't hold this house in
a Calgary winter. Its curve gives a heat pump 20 % of its rated heat at −30 °C. On 8 March the typical year reaches
−31.1 °C, and the air inside falls to 1.7 °C the next morning. Over the year the air is below 18 °C for 290 hours on
23 days, and below 10 °C for 91 hours. Both programs agree on this, to the second. The house is a guess and the curve is
GridLAB-D's generic machine, not a cold-climate heat pump: backup heat and measured curves are slice 3.

**A finding from the sun.** The first case with the sun failed by 1.1 mK while the sun matched to 1e-12 W. GridLAB-D's
unit file puts 0 °C at 273.14 K, not 273.15, and 0 °F at 459.65 °R, not 459.67, with a rankine of 0.55555556 K. So
every temperature it reads from a TMY3 file comes out about 0.002 °F warm: 5 °C becomes 41.001995994784068 °F. The
three constants are now in the station file (`settings.tmy3_reading`), and the port reads its TMY temperatures through
them. No limit was changed.

**Limits first, again.** The sun's limit, its heat within a part in a billion of GridLAB-D's peak, was committed
before its first comparison (`f62cb3b`), and the cooling's and heat pump's, each energy within a part in a thousand,
before theirs (`ec5cc5a`). After the first run of the heat pump, the planted faults on its COP read as inert: a COP
changes what a machine draws, not the temperatures, and the test of inertness looked only at temperatures. That test
now counts any energy that moves by a part in 10^12. Then one fault was missed: the heat pump's COP 1 % low in July,
when it heats for 2 MJ of a 342 MJ week. The judge now checks the draw while heating and while cooling apart, each
against its own total, and catches it. The pass limit didn't change.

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
the port's answer, in the eight cases of slice 1. Slice 2 adds six for the sun (the window's aperture, the mass's share
of the sun, the latitude by one minute of arc, the sun's place half an hour early, the sky an hour early, the diffuse
light halved) and six for the machines (each rated capacity and COP, the latent share and the fan). A fault that
changes nothing in a case, such as a longer wait where the thermostat never waits or the air conditioner's COP in
January, is counted apart, as inert. Over the 15 cases the judge caught 160 of the 160 faults that changed the
port's answer, and 10 changed nothing. The real house's year adds 14 of 14.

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
| `src/run.rs` | A house through time: devices, heating, cooling, the thermostat's three modes, on GridLAB-D's whole-second clock |
| `src/sun.rs` | The sun's angles and the light on eight walls, from GridLAB-D's `climate/solar_angles.cpp` |
| `src/hvac.rs` | A heat pump's and an air conditioner's curves, and the latent load, from `house_e::update_system` |
| `src/gld.rs` | GridLAB-D's units as it counts them. Its Btu is 1/3,412 of a kilowatt-hour |
| `gridlabd/Dockerfile` | GridLAB-D 5.3.0 from PNNL's GitHub release |
| `../homecheck/` | The adapter: the readers of the data files, the EPW reader and the TMY3 writer, the deck, the judge, the planted faults and the literals check |
| `MATH.md` | The mathematics of the house, what is proved, and the papers behind it |
| `../homelaw/` | The proofs: the closed form solves the house's equations over the reals, and the heat ledger holds over any interval |

Units are SI inside.

## What is not ported yet

- Auxiliary heat behind a heat pump, with its deadband, timer and lockout strategies. A heat pump here has none, as
  the case writes for GridLAB-D too.
- A two-speed fan, demand response's offsets, and opening windows.
- GridLAB-D's sun when it has no TMY file: its climate then works the sun out at every step from the light it is
  given, not hour by hour. And its linear and quadratic interpolation between hours.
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
