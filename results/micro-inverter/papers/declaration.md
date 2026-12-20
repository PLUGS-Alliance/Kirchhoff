# What this inverter is

**This is a design on paper. Nobody has built it, no laboratory has tested it, and it has no certificate.** This page is made from the device file and the last run by `papers/build.py`, so it can't say anything else than they do.

| | |
|---|---|
| Model | micro-inverter-250 |
| Into the house | 250 W at 120 V and 60 Hz. Never more than 3 A, also with a program that has forgotten its limits |
| From the panel | One panel: 38.6 V open, 9.2 A short |
| Program | SHA-256 `678cec1ed3c359931c8a4bc8629150d5cd459e9d6d49fe2ccbd07390c636d8a5`, 11444 bytes |
| Settings | BC Hydro's, and no others. They are built into the program and locked in the factory. A unit for another province holds another program, with another hash |
| Serial number, date, maker | ______________ |

## The limits that it keeps

K: read in the source. E: second-hand or an estimate.

| What | Limit | From | |
|---|---|---|---|
| Stops when the grid goes | within 160 ms | BC Hydro, DGTIR-100 Rev 3, cl 4.1.9.3, p. 23: from when the island forms | K |
| Stops over | 120 % | BC Hydro, DGTIR-100 Rev 3, Table 2, p. 35 | K |
| … in | at most 160 ms | BC Hydro, DGTIR-100 Rev 3, Tables 2 and 3, p. 35 | K |
| Stops over | 110 % | BC Hydro, DGTIR-100 Rev 3, Table 2, p. 35 | K |
| Stops under | 88 % | BC Hydro, DGTIR-100 Rev 3, Table 2, p. 35 | K |
| … in | at most 2 s | BC Hydro, DGTIR-100 Rev 3, Table 2, p. 35 | K |
| Stops under | 50 % | BC Hydro, DGTIR-100 Rev 3, Table 2, p. 35 | K |
| Stops under | 59 Hz | BC Hydro, DGTIR-100 Rev 3, Table 3, p. 35, fixed set point | K |
| Stops over | 61 Hz | BC Hydro, DGTIR-100 Rev 3, Table 3, p. 35 | K |
| Waits before it comes back | at least 300 s | BC Hydro, DGTIR-100 Rev 3, cl 4.1.9.4, p. 23 | K |
| Then climbs to full power over | 300 s | IEEE 1547-2018, not read here: its figures are as others quote them, cl 4.10.3, read second-hand | E |
| Stops when the voltage jumps past | 137 % | Hydro-Quebec, E.12-07, Table 3, notes 1 and 3: of the rated voltage, and the voltage is the RMS of the fundamental | K |
| … in | at most 17 ms | Hydro-Quebec, E.12-07, Table 3, note 3: it has to block or trip within 0.017 s | K |
| Distortion of the current | at most 5 % | typical, IEEE 1547's limit for the current's total distortion | E |
| Direct current | 0.5 % of the rated current | IEEE 1547-2018, not read here: its figures are as others quote them, read second-hand: the direct current in the output as a part of the rated current | E |

## Why it has no update

It has no radio, no port and no account, so nobody can reach it from outside. Its chip is locked in the factory: the debug port is shut for good, and no page of the program can be written. A certificate is for one program, and an update would end it. If a fault in the program is found, the unit is swapped.

- Security fixes, as a free swap, until: ______________
- To report a weakness: ______________. An answer comes within ______________ days.
- At its end, send it back to: ______________

## What it's made of

1750 g, and 97% of it has a place to go. The box is bought with 75 % recycled metal, on the mill's certificate: 916 g, or 52% of the whole.
