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

**Nothing here was measured on a real house.** The five houses are guesses at real ones, marked `?` in their files.
The check says that the port does what GridLAB-D does. It doesn't say that GridLAB-D's house is right.

## What came out

All five cases pass against GridLAB-D, run on 20 December 2026. The port and GridLAB-D agree to rounding.

| Case | Four figures apart | Air and mass apart, at worst over 1,440 minutes | Heating switches, here and in GridLAB-D | Furthest switch | Heat in the day |
|---|---|---|---|---|---|
| 1960s bungalow, floating | 4.9e-16 | 5.4e-13 K | 0 and 0 | | |
| 1960s bungalow, gas furnace | 4.9e-16 | 4.8e-12 K | 499 and 499 | 0 s | 525.86 MJ in both |
| New two-storey, gas furnace | 4.1e-16 | 1.9e-12 K | 198 and 198 | 0 s | 324.31 MJ in both |
| GridLAB-D's default house, floating | 3.6e-16 | 6.3e-13 K | 0 and 0 | | |
| GridLAB-D's default house, resistance heat | 3.6e-16 | 7.4e-13 K | 259 and 259 | 0 s | 739.80 MJ in both |

The limits were set and committed before the first comparison ran (`kirchhoff@d8bccfc`): the four figures within a
part in a billion, a floating house within a microkelvin, a controlled house within 0.01 K, each switch within 2 s,
and the day's heat within 0.1 %.

**Planted faults.** `homecheck planted` changes one thing in the port's copy of a case, such as the air-to-mass
conductance by 0.1 %, the air's capacity by 0.1 %, one device's heat by 1 %, the outdoors by 0.01 K, the thermostat's
band by 1 % or its wait by one second. The judge caught all 34 faults that changed the port's answer, in the five cases.
In two of them the thermostat never waits, since its cycles are longer than 120 s, so a longer wait changed nothing
there. Those two are counted apart, as inert.

## How to run it

```
docker build -t kirchhoff/gridlabd:5.3.0 home/gridlabd     # once: PNNL's release, checked by its sha256
bazel build //homecheck
python3 home/run.py                                        # every case: deck, GridLAB-D, judge
bazel-bin/homecheck/homecheck planted home/cases/bungalow-1960-furnace.json results/home/bungalow-1960-furnace
```

`homecheck deck` writes the case as GridLAB-D's model, and `homecheck judge` runs the case in Rattle and judges
GridLAB-D's answer. `home/run.py` only moves files and starts programs, since Rattle can't start a process. This is
the twin's pattern with ngspice. GridLAB-D runs in an Ubuntu 24.04 container, since PNNL's build needs a newer C
library than Pop!_OS 22.04 has.

## The files

| File | What it holds |
|---|---|
| `src/house.rs` | Properties to the four figures, with GridLAB-D's defaults |
| `src/etp.rs` | The two temperatures' exact course, and when the air reaches a temperature |
| `src/run.rs` | A house through time: devices, heating, thermostat, on GridLAB-D's whole-second clock |
| `src/gld.rs` | GridLAB-D's units as it counts them. Its Btu is 1/3,412 of a kilowatt-hour |
| `cases/*.json` | Five houses, each with its devices, heating, thermostat and a made-up cold day |
| `gridlabd/Dockerfile` | GridLAB-D 5.3.0 from PNNL's GitHub release |
| `../homecheck/` | The deck, the judge and the planted faults |

Units are SI inside. A case gives RSI values in m²·K/W, as NRCan's EnerGuide files do.

## What is not ported yet

- Heat pumps, with GridLAB-D's curves of capacity and efficiency against the outdoor temperature, and auxiliary heat.
- Cooling, humidity and the latent load.
- Solar gain through the windows, which needs GridLAB-D's climate module and a weather file.
- GridLAB-D's own end uses and their daily shapes: water heater, refrigerator, lights, plugs, dryer, range, EV charger.
- The fan, the panel's breakers, and power that depends on the voltage.
- GridLAB-D's defaults for R-values by level of thermal integrity, and its window tables.

## Licence

GridLAB-D is under Battelle's licence, which allows a port and asks that its notice be kept. The notice is in
[`../NOTICE`](../NOTICE), and the licence in [`GRIDLABD-LICENSE`](GRIDLABD-LICENSE). The equations were read from
`residential/house_e.cpp` and written again in Rattle. No code was copied.
