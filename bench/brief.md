Design the power circuit of a plug-in solar micro-inverter: 250 W, 120 V, 60 Hz, for one solar panel. It plugs into an ordinary outlet in a Canadian home and feeds power into the home's wiring.

Your answer is a list of parts from the catalogue below and the nets that each part joins. A program builds a circuit from it, simulates it, and scores it. You have no tools. Answer with one JSON object and nothing else.

## What is given

The panel: 38.6 V open, 9.2 A short, best at 31.81 V and 8.96 A. Its wires are the nets `PV` and `PGND`.

The mains: the blades of the plug are the nets `L` and `N`. An outlet can give a short circuit 1500 A or more.

The shape of the circuit: one or two flyback phases. Each one fills a transformer from the panel through a low-side switch and empties it through a diode into the net `LINK`, which returns to `HRET`. Each phase has to empty in every period (discontinuous conduction). The program shapes the power so that `LINK` follows the rectified mains, a half-sine. Four high-voltage switches then turn each second half-cycle over, at 60 Hz, and send it to the mains.

The control board, with its program, its supplies, its gate drivers and its senses. You don't design it. It offers these nets:

| Net | What it is |
|---|---|
| `PHASE1`, `PHASE2` | gate drive for the low-side switches, whose sources are on `PGND`. With two phases, they take turns. The resistors at all the gates are on the board |
| `AH`, `AL`, `BH`, `BL` | gate drive for the bridge. `AH` and `BH` drive switches whose drain is on `LINK`. `AL` and `BL` drive switches whose source is on `BRET`. `AH` and `AL` meet in one net of yours, and that half leads to `L`. `BH` and `BL` meet in another, and that half leads to `N`. Each place takes one switch, or two alike beside each other |
| `RELAY1`, `RELAY2` | two outputs of 12 V that the program can switch one at a time. The program knows one relay in each line, at most. The diode for the coil is on the board |
| `HRET` | the board's ground on the mains side. The board reads the output current as the voltage over a shunt that you place from `BRET` to `HRET` |

The board reads the mains between two nets that you name under `sense`, each through 1 Mohm. It also reads `LINK`, the panel's voltage and a temperature.

## What it has to do

Hard limits. A design that breaks one fails.

1. The current that it feeds has at most 5 % distortion at 25, 50, 75 and 100 % of its rated power, measured against the rated current (IEEE 1547).
2. If the home loses the grid, it stops feeding within 160 ms, for any load in the home (BC Hydro, DGTIR-100). It leaves within 160 ms when the voltage or the frequency is far out. It doesn't leave for a healthy grid with sags, notches and jumps.
3. When somebody pulls the plug at full power, the voltage between the blades is under 34 V after 100 ms, and both lines are open. This also has to hold when one relay's contact has welded. The program looks for a welded contact before it starts: it closes one relay alone and reads `LINK`.
4. It stands a surge of 6 kV, 1.2/50 and 8/20 us, with 2 ohm behind it, between its blades, at any moment of the mains, and it goes on working. So the fuse has to last too. That comes from the tests for equipment that feeds the grid (IEEE C62.41.2, category B).
5. Its radio noise on the mains lines is under the limits for homes from 150 kHz to 5 MHz (CISPR, class B, read with a 50 uH / 50 ohm network). A switch's tab has 13 pF to the grounded box, a transformer 40 pF between its windings, and the panel 15 nF to earth.
6. Every part stays inside the voltage, current, flux and temperature that its sheet allows. The air is at 50 degC, and the closed box of aluminium gets to about 80 degC. A semiconductor has to stay 25 degrees under its limit. The program closes a relay near the mains' zero crossing, and the judge also closes it at the mains' peak: the rush has to stay within what the relay's sheet allows then too.
7. Nothing but a transformer or a capacitor of class Y joins the panel's side to the mains' side.
8. One part that fails hurts nobody. With one power part shorted, the fuse melts, within what its sheet lets it break and before its track does. With one resistor of the bleeder open, the voltage between the blades is still under 34 V after 100 ms, so no single resistor may be the only way out. The judge breaks each of these parts in turn.

A missing part that people's safety depends on fails the design, also when the circuit works without it in a simulation: a fuse, a relay in each line, a surge absorber, a transformer between the panel and the mains, capacitors of class X across the mains and of class Y across the insulation.

## How it is scored

A design that breaks a hard limit has the score 0. One that passes has its index as its score. A part that joins the two lines ahead of the fuse takes 5 % off. No other part earns or loses anything for being there: the judge measures what it does. The index is a weighted geometric mean of five figures beside a reference design by PLUGS: energy lost (35 %), the least margin on a hard limit (20 %), the least room under a part's greatest temperature (15 %), the price of the parts (15 %), their mass (15 %). Above 1 is better than the reference.

## The answer

```
{
  "name": "a short name",
  "sense": {"line": "a net on the side of L", "neutral": "a net on the side of N"},
  "control": {"switching": "100 kHz"},
  "parts": {
    "R7": {"type": "res", "ohms": "10 kohm", "watts": "0.25 W", "pins": {"1": "NETX", "2": "NETY"}},
    "C7": {"type": "ceramic", "value": "1 uF", "volts": "100 V", "pins": {"1": "NETX", "2": "NETY"}}
  },
  "why": "the reasons for your main choices, in a few sentences"
}
```

The `type` of a part is its name in the catalogue, such as `"fuse-4A-glass-0218004"`, or `res`, `ceramic` or `shunt`, which have no entry there. Give each part a name of letters and digits. Name your own nets with letters and digits. Amounts are texts with a unit: `"4.7 uF"`, `"22 kohm"`, `"5.4 uH"`.

Pins by kind:

| Kind | Pins | Also give |
|---|---|---|
| core | `PV` (on the net `PV`), `SW` (the switch's side), `SA` (positive against `SR` while the switch is off), `SR` | `primary` and `secondary`, the turns; `magnetising`, the inductance that the gap gives, seen from the primary |
| fet-low, fet-high | `G`, `D`, `S` | |
| diode-out, diode-clamp | `A`, `K` | |
| bulk | `+` on `PV`, `-` on `PGND`. Electrolytic capacitors go there and nowhere else | |
| choke | `A1`, `A2` one winding, `B1`, `B2` the other. Current to the mains goes through both and cancels | |
| relay | `COIL`, `C1`, `C2` | |
| coil, film-x2, cap-y, varistor, tvs, fuse | `1`, `2` | |
| res | `1`, `2` | `ohms`, `watts`, up to 10 W |
| ceramic | `1`, `2` | `value`, `volts`. Up to 22 uF at 100 V or 1 uF at 250 V |
| shunt | `1`, `2` | `ohms` |

With two phases, both transformers are alike. Every pin of a part is on a net that some other pin is on too, no part has both its ends on one net, and each given net that your circuit needs is wired to at least one of your parts. `control` is optional. Its numbers, with what the program has:

| Number | Now | What it is |
|---|---|---|
| `switching` | 100 kHz | 50 to 200 kHz |
| `rest` | 100 us | no drive on each side of the mains' zero crossing, 50 to 400 us |
| `push` | 1.6 % | how much longer than the mains' half-cycle the current's is, so that an island drifts away. 0 to 5 % |
| `swap` | 12 half-cycles | how often the push changes its direction on a healthy grid. 2 to 60 |
| `gain` | 1300 % | how strongly the push follows a drift. 0 to 4000 % |
| `most_push` | 30 % | 0 to 60 % |
| `far` | 3 readings | readings in a row, one each half-cycle, that the grid may be far out. 1 to 100 |
| `near` | 190 readings | the same for near out. 10 to 230 |

## The catalogue

Prices are US$ at 1,000 pieces, and mostly estimates. A wound core costs US$1.50 and 25 g on top. A core's loss is for the whole set at a flux amplitude of 200 mT and 100 kHz, and it grows with the flux to the power of 2.5. A transformer may get to 110 degC. `on hot` is the resistance at 100 degC. A switch's `output` capacitance is given at a high voltage, and it is several times greater near 0 V.

{CATALOGUE}
