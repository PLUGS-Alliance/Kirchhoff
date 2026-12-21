# The mathematics of the home

This file sets out the mathematics of the `home` crate. It says which parts are proved in Rattle and which are only
checked against GridLAB-D. Line numbers are in GridLAB-D 5.3.0, `residential/house_e.cpp`, tag `v5.3.0`, commit
`1b2e463`. Marks: **K** found by us at the source, **E** named by a source we found, not found ourselves.

## 1. The house: two nodes

A house has two temperatures: the air, Ta, and the mass of its walls and contents, Tm. Four figures join them:

| Figure | What it is | From the house's properties | house_e.cpp |
|---|---|---|---|
| UA | Conductance from the air to the outdoors, W/K | Area over RSI for the roof, floor, walls, windows and doors, plus ρ·cp·V·(air changes) | 1776, 1784, 1786 |
| Ca | The air's heat capacity, J/K | 3·ρ·cp·V. The 3 stands for the surfaces that warm with the air | 1760 |
| Cm | The mass's heat capacity, J/K | Mass per floor area times floor area, less 2·ρ·cp·V | 1883 |
| Hm | Conductance between the air and the mass, W/K | Surface coefficient times the inside surfaces: walls less windows and doors, interior walls, ceilings | 1884–1888 |

With the outdoors at To, the heat into the air Qa and into the mass Qm (lines 2249–2250), each held between two
events:

    Ca Ta' = Hm (Tm − Ta) − UA (Ta − To) + Qa
    Cm Tm' = Hm (Ta − Tm) + Qm

Qa is the heating, plus the part of the devices' heat and of the sun's heat that warms the air at once. Qm is the rest
of the devices' and the sun's heat.

This is Sherman, Adams and Sonderegger's model of equivalent thermal parameters, with one node for the air and one for
the mass. GridLAB-D's code says the method came from Rob Pratt and Todd Taylor about 1990 (line 77).

## 2. The exact solution between two events

Take Tm from the air's equation, Hm Tm = Ca Ta' + (UA + Hm) Ta − UA To − Qa, and put it in the mass's equation. Ta
then meets one equation of second order:

    A Ta'' + B Ta' + C Ta = Hm (Qa + Qm + UA To)
    A = Ca Cm,   B = Cm (UA + Hm) + Ca Hm,   C = UA Hm

GridLAB-D's a, b and c (lines 2156–2169) are A, B and C divided by Hm.

**The rates are real and distinct.** The discriminant is a square plus a positive term:

    B² − 4AC = (Cm (UA + Hm) − Ca Hm)² + 4 Ca Cm Hm²  >  0

So the polynomial A r² + B r + C has two real roots, r1 ≠ r2.

**Both rates are below zero.** If r ≥ 0, every term of A r² + B r + C is at least 0, and C = UA·Hm is above 0, so
the sum can't be 0. So each term of the solution dies away.

**The solution.** With the equilibrium Teq = To + (Qa + Qm)/UA (line 2256):

    Ta(t) = k1 e^(r1 t) + k2 e^(r2 t) + Teq
    Tm(t) = A3 k1 e^(r1 t) + A4 k2 e^(r2 t) + Teq + Qm/Hm,   A3,4 = (Ca r1,2 + UA + Hm)/Hm

These are lines 2664–2670, with A3 and A4 from lines 2184–2185. The start fixes k1 and k2 (lines 2259–2261):

    k1 = (r2 (Ta(0) − Teq) − Ta'(0)) / (r2 − r1),   k2 = Ta(0) − Teq − k1

Ta'(0) comes from the air's equation at the start.

**A finding in GridLAB-D.** GridLAB-D refuses UA < 0 (line 2153) but accepts UA = 0. Then C = 0, one rate is 0, and
Teq = d/c (line 2256) divides by zero. The port can't reach this: `house.rs` refuses an RSI or a net wall area of 0 or
less, so the walls alone give UA > 0.

## 3. The first law

At each moment, what the air and the mass gain together is the heat put in less the heat lost through the envelope:

    Ca Ta' + Cm Tm' = Qa + Qm − UA (Ta − To)

Over any interval from x to y, the house keeps its heat ledger:

    Ca (Ta(y) − Ta(x)) + Cm (Tm(y) − Tm(x)) = (Qa + Qm)(y − x) − UA ∫ₓʸ (Ta − To) dt

The integral of the closed form is itself closed:

    ∫ₓʸ Ta dt = (k1/r1)(e^(r1 y) − e^(r1 x)) + (k2/r2)(e^(r2 y) − e^(r2 x)) + Teq (y − x)

The proof needs no integral taken by steps. Let F be that antiderivative. The quantity
Ca Ta + Cm Tm + UA F(t) − (Qa + Qm + UA To) t has a derivative of zero at every moment, so it doesn't change.

## 4. The thermostat

The thermostat makes the house a hybrid automaton (Henzinger; Alur and others). It has a mode, off or heating. In each
mode the temperatures flow by the solution above, with the heating's power in Qa or not. A guard on Ta changes the
mode:

- heating starts when Ta falls to the setpoint less half the deadband, `TheatOn` (line 3089);
- heating stops when Ta rises to the setpoint plus half the deadband, `TheatOff` (line 3090);
- after a switch, no switch comes for the cycle time, 120 s by default (lines 1798, 2927–2928).

GridLAB-D finds when Ta next meets a guard with `e2solve` (line 2930, `solvers.cpp`). It moves its clock in whole
seconds, so each event falls on the next whole second. The port finds the same moment by bisection on the closed form,
to within the station's `crossing_within` (1 µs), and rounds up in the same way. So every switch in the five cases
falls on the same second as GridLAB-D's.

## 5. Units

The port works in SI. GridLAB-D works in Btu, °F and hours. Its Btu is 3,600,000/3,412 J, from 3.412 Btu/h per watt
(`residential.h:25–26`). That is 4 parts in 100,000 more than the international table's Btu, 1,055.056 J. A check to
a part in a billion has to know which Btu a figure is in, so the unit is written `BtuGLD` in the data files.

## 6. What is proved, and what is not

The crate `homelaw` proves these, with no axiom. `bazel build //homelaw` checks them. The algebra holds in any ordered
field. The calculus holds over the real numbers of Rattle's `reals` library, with e^x as that library's series.

| Theorem | File | What it says |
|---|---|---|
| `first_law` | `proofs/Etp.antt` | Adding the two equations gives the first law at each moment |
| `discriminant`, `discriminant_pos` | `proofs/Etp.antt` | B² − 4AC is the square plus 4 Ca Cm Hm², so above 0 when Ca, Cm, Hm > 0 |
| `decays` | `proofs/Etp.antt` | No root is 0 or above, when Ca, Cm, Hm, UA > 0 |
| `solves`, `mass_follows`, `closed_form` | `proofs/Etp.antt` | At the roots, the closed form for the air and the mass that it gives meet both equations |
| `start` | `proofs/Etp.antt` | GridLAB-D's k1 and k2 give the air its temperature and its rate at the start |
| `gridlabd_mass` | `proofs/Etp.antt` | GridLAB-D's Tm with A3 and A4 is the mass that the air's equation gives |
| `decay` | `proofs/Flow.antt` | d/dt k e^(rt) = r k e^(rt), on every interval |
| `air_slope`, `air_bend`, `mass_slope` | `proofs/Flow.antt` | The closed forms have the first and second derivatives used above |
| `house` | `proofs/Flow.antt` | Over the reals, the closed form solves both of the house's equations at every moment, and keeps the first law |
| `ledger` | `proofs/Flow.antt` | The heat ledger over any interval, with the closed form's own integral |
| `within` | `src/lib.rt` | Code with a proved contract: true only if no difference is above the limit. `homecheck` doesn't call it yet |

To check that the prover refuses a false law, six were planted, one at a time, and each was refused: 3 in place of
4 in the discriminant, + in place of − in the first law, a root at or above 0, − Qm in place of + Qm in the mass's
equation, a derivative without its r, and + in place of − in the ledger.

What isn't proved:

- **That the floating-point code computes these formulas.** `home/src` is Rattle's `.rs` dialect, proved
  memory-safe only. GridLAB-D checks the floats, to 5e-12 K over a day and 8e-12 K over a year, but that is a test,
  not a proof. A proof would need `.rt` contracts that tie each `f64` result to a real number within a bound. Rattle's
  `f64::exp` has such a contract (`Near64`, in `library/core/specs/Numbers/Elementary.antt`). The bound would then
  have to be carried through about 30 operations, and it grows where r2 − r1 is small, since k1 divides by it. This
  is the main thing that blocks a proof from the house's properties to the floats.
- **That the formula with the square root gives the roots.** The theorems take r1 and r2 as roots. The step from
  (−B ± √(B² − 4AC))/2A to a root uses the library's square root, and is next.
- **The thermostat.** That a switch comes at the first moment the air meets a guard, and the wait, are checked
  against GridLAB-D only.
- **The ledger's j1 and j2.** The `ledger` theorem takes j1 and j2 with r1 j1 = k1 and r2 j2 = k2. They exist
  because neither rate is 0. `decays` shows that no rate is at or above 0, but the library's constructive order
  needs one more step to divide by r.

## 7. Sources

**K, found by us.** Each DOI resolves on Crossref to the title and authors shown.

- Sherman, M. H., Adams, J. W., Sonderegger, R. C. (1983). Simplified thermal parameters: a model of the dynamic
  performance of walls. ASTM STP. doi:10.1520/STP29457S
- Chassin, D. P., Schneider, K., Gerkensmeyer, C. (2008). GridLAB-D: An open-source power systems modeling and
  simulation environment. IEEE PES T&D. doi:10.1109/TDC.2008.4517260
- Chassin, D. P., Fuller, J. C., Djilali, N. (2014). GridLAB-D: An agent-based simulation framework for smart grids.
  Journal of Applied Mathematics. doi:10.1155/2014/492320
- Fuller, J. C., Schneider, K. P., Chassin, D. (2011). Analysis of residential demand response and double-auction
  markets. IEEE PES General Meeting. doi:10.1109/PES.2011.6039827
- Henzinger, T. A. (1996). The theory of hybrid automata. LICS. doi:10.1109/LICS.1996.561342
- Alur, R., Courcoubetis, C., Halbwachs, N., Henzinger, T. A., and others (1995). The algorithmic analysis of hybrid
  systems. Theoretical Computer Science 138. doi:10.1016/0304-3975(94)00202-T
- McConnell, R. M., Mehlhorn, K., Näher, S., Schweitzer, P. (2011). Certifying algorithms. Computer Science Review 5.
  doi:10.1016/j.cosrev.2010.09.009. Why a judge that checks an answer can be smaller than the program that makes it
- Crawley, D. B., Lawrie, L. K., and others (2001). EnergyPlus: creating a new-generation building energy simulation
  program. Energy and Buildings 33. doi:10.1016/S0378-7788(00)00114-6. The heat balance by layers, for a second
  opinion
- GridLAB-D's documentation of the house:
  https://gridlab-d.readthedocs.io/en/docs/docs/3.0%20-%20Modeling%20Reference/Modules/Residential/2.0%20-%20house-e/
- GridLAB-D's documentation of the closed-form solution:
  https://gridlab-d.readthedocs.io/en/docs/docs/3.0%20-%20Modeling%20Reference/Modules/Residential/ETP_closed_form_solution/
- GridLAB-D 5.3.0's source, `residential/house_e.cpp` and `residential/solvers.cpp`, BSD-style licence (Battelle)

**E, named by GridLAB-D's page on the closed form, not found by us:** Sonderegger (1978); Subbarao (1981); Wilson and
others (1985); Pratt and Taylor (1994); R. G. Pratt, "ETP Solution", a PNNL worksheet of 27 May 2008. The same page
says that its derivation for a forced condition "appears to be incorrect". The proofs here don't rest on it: they
derive the solution again from the two equations.
