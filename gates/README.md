# gates: the Bench's gates and score, in Rattle

This crate does what four Python modules of the Bench did, and gives the same answers. All four were retired on
21 December 2026 (`BENCH-IN-RATTLE.md`); their last version is in git's history.

| Python | Rattle | What it does |
|---|---|---|
| `bench/deck.py` (`Circuit`, `si`, `beside`) | `src/circuit.rs`, `src/amount.rs` | Asks a device file what is in it: parts, kinds, pins, nets, what carries the main current. |
| `bench/complete.py` | `src/complete.rs` | Finds each function that a working micro-inverter must have, and the share it has. |
| `bench/small.py`, `bench/stations.py` | `src/small.rs`, `src/trace.rs`, `src/stations.rs` | The control board's 26 rules. |
| `bench/score.py`, `bench/classspec.py` (formula only) | `src/score.rs`, `src/gate.rs` | The score and the index against the best so far. |

`cli/` is the `gates` program. It reads the files and prints JSON:

```sh
bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //gates/cli:gates_cli
bazel-bin/gates/cli/gates_cli complete DEVICE.json [--kinds bench/kinds.json] [--limits gates/tests/limits.json]
bazel-bin/gates/cli/gates_cli small DEVICE.json
bazel-bin/gates/cli/gates_cli score RESULT.json REFERENCE.json [--weights bench/weights.json]
bazel-bin/gates/cli/gates_cli best results/bench/*.json
```

## Code holds methods, files hold facts

The crate reads its facts from the files the Python reads (`DATA-MODEL.md`). Each of these is read by both, so the two cannot
drift:

| File | What it holds | Read by |
|---|---|---|
| `bench/kinds.json` | The kind of each type of part, and (`power_pins`) which pins carry the main current for each kind. | `circuit.rs`, `circuit_stations/` |
| `bench/functions.json` | Each function that `complete` looks for: its name, whether a design fails without it, its weight, the requirement behind it. | `complete.rs` |
| `bench/board.json` | What the control board's rules take for granted: gate charges, the resistance that ties two grounds, the touch current, the phase delay, resistor bodies, and what the program takes each chip net for (its orders, the phases' among them, and its reads). | `small.rs`, `trace.rs` |
| `bench/family.json` | Which net plays which part (`roles`: the panel, the line, the link and their returns; the gate pin; the kinds on the way to the mains), the chip's ground, supply, read nets and panel pin (`sense`), the drivers' ground and the chip's pins that stop, reset and start it (`board`), what the reference's own types are (`reference_types`), and the shunt's type (`builder.derive`). | `family/`, `circuit_stations/`, `roles.rs` |
| `bench/circuit.json` | `nets.reads`: the chip's pins that read the line, the neutral and the link. | `circuit_stations/`, `roles.rs` |
| `bench/weights.json` | The weights of the index. | `score.rs`, `classspec/` |

The Python modules above read them too, until they were retired on 21 December 2026.

The limits of the specification come in through the `Limits` port (`src/data.rs`). The program's adapter reads a flat JSON
map; `gates/tests/limits.json` is the default profile's, made from `bench/spec.py` and checked against `//spec` (below).

Each run's stamp names the Bench by hashing its graders, the list in `engine/engine.json`'s `stamp.graders`. It hashed
`bench/*.py` but no facts file, so moving facts out of the code would have taken them out of the stamp.
`bench/kinds.json`, `bench/functions.json` and `bench/board.json` are now in its list.

The core functions take values and return values. Reading files happens only in `cli/src/main.rs`.

No net, designator or part type of this device, and no pin of its controller chip, is written in the crate's code (since 21 December 2026, `DATA-MODEL.md`
"Names of this device in the gates"). `src/roles.rs` reads them from `bench/family.json` and `bench/circuit.json` into `Roles`,
and `Circuit::new(device, kinds, roles)` keeps the roles and the kinds; the command line takes `--family` beside `--circuit`.
A copy of every device and of those files with every net and designator renamed gives the same findings.

**Not yet so.** The rules still name the pins of the control board's drivers and supplies (`VDDA`, `VSSA`, `DT`, `DIS`, `FB`,
`EN`, `INA`, `OUTA`, `+IN` and the like), whose home is each type's pin list with a function role (`DATA-MODEL.md`, Not done yet
2), and the thresholds written into each rule (100 ohm for a supply path, 1 to 100 kohm for a gate pull-down, 1.5 V, 6 A,
300 ns, 90 nF, 8 to 33 pF, 10.5 to 13.5 V, 1.173 V, and the like). They match a fuse and a thermistor by the kind's word in the
type's name (`contains("fuse")`), as `small.py` did. The Python held all these in code too, until it was retired. "Not done yet" says how to move
them.

## A class is asked for its own functions (22 December 2026)

`complete` runs the checks that the class's functions file lists, and no others. `bench/functions.json` lists the
micro-inverter's 16, `bench/smart-plug/functions.json` a plug's 6. The code has 17, and refuses a file that asks for one it
hasn't, by name. So a plug is no longer asked for a transformer, and a class that needs a new check needs new code.

- **A name that a check needs, and the class's files don't give, is refused by that check**: "the class's file of roles has no
  roles.drive_pins, and the check two_contacts asks for it". A class with no builder of hand-ins gives its names in
  `files.roles`. The control board's rules (`small`) still ask for all of them.
- **`contact` says its `sides`.** An inverter opens the line and the neutral, a plug the line. What an open contact has to keep
  off the mains is `roles.beyond`: the link for an inverter, the outlet for a plug.
- **`weld_told` is new**: is any part joined to the nets beyond the relay? Without one nothing can tell that the contact has
  welded. The micro-inverter's file doesn't list it, for its relays are tried through the link (`circuit_stations/`, `weld`).
- **No figure of the reference's parts is in the code.** It took 4 A for a fuse that didn't say, 16 A for a relay, 150 V for a
  varistor. These stand in `bench/family.json`, `reference_types.figures`, and only that class gets them. A plug's part that
  doesn't give its figure is refused.
- **A class with no low line in its circuit facts carries `rating.current`**, and its power comes and goes at twice
  `rating.frequency`.
- **The command line took every design for one of the pinned class.** It looked for the design in the second argument, and the
  design is the first. So a plug was judged by the inverter's files. It takes the design's own class now.

The kept answers of all 8 devices (`gates/golden`) are the same. (Bench version 2 made them again on 22 December 2026. In `small` only the findings on the relays' coils changed, and every verdict stayed. In `complete` the figures are the same, and `in_score` and `safety` are new.) The grade of a whole plug doesn't run the gates yet: the engine
runs them for hand-ins alone, so a plug's functions are looked at by the command only.

## The mathematics, and where it comes from

### The score

```
score = safety × index        if every gate holds
score = 0                     otherwise
index = Π_k r_k^{w_k} = exp(Σ_k w_k · ln r_k)
r_k   = clamp((x_k / x_k^ref)^{d_k}, 1/3, 3)
```

`safety` is 1 less the weight share of the missing rows of `bench/functions.json` that say `in_score`. Since version 2 of
the Bench that is one row, the parts across the line ahead of the fuse, so it is 1 or 0.9483. Version 1 had
`completeness` in its place, the share of every row, a choke and a clamp included
([`outcomes/VERSION-2.md`](../outcomes/VERSION-2.md)). Completeness is still worked out and told.

`x_k` is a figure of merit (loss, margin, heat, price, mass), `x_k^ref` the reference design's, `d_k = +1` where more is better
and `−1` where less is, and `w_k` the weights in `bench/weights.json` (0.35, 0.20, 0.15, 0.15, 0.15; they sum to 1).

The index is a weighted geometric mean of ratios. Its logarithm, `Σ w_k ln r_k`, is an additive multi-attribute value function
in which each attribute's value function is the logarithm of its ratio to the reference. The additive form is the one that
multi-attribute value theory justifies when the attributes are mutually preferentially independent (Keeney and Raiffa,
*Decisions with Multiple Objectives: Preferences and Value Tradeoffs*, Wiley, 1976, chapter 3). The logarithm gives two
properties that the Bench wants:

1. **No unit matters.** Each figure enters only as a ratio to the reference, so changing a unit (grams to kilograms, dollars to
   cents) changes nothing.
2. **Limited substitution.** A ratio near zero takes the product toward zero, so one good figure cannot buy back a very bad
   one. The United Nations' Human Development Index moved from an arithmetic to a geometric mean of its three dimension indices
   in the 2010 Human Development Report for this reason.

The clamp to [1/3, 3] bounds each factor, so no one figure can move the index by more than a factor of `3^{w_k}`.

What follows from the formula, over the reals:

- **A failed gate scores 0.** By definition.
- **The reference scores 1.** Every ratio is 1, so every logarithm is 0, the index is `exp 0 = 1`, and a reference with nothing
  across the line ahead of the fuse has safety 1.
- **The score never falls when one figure improves.** `x ↦ (x/x^ref)^{d}` rises with the figure in its better direction, the
  clamp does not reverse order, `ln` rises, a non-negative weight keeps order, and `exp` rises.

The index against the best so far (`classspec.py`) is the same mean with each ratio taken against the best figure among ranked
designs and clamped to [1/3, 1].

### The gates as properties of a graph

A device file is a graph: nets are vertices, and each part joins the nets at its pins. `deck.py`'s questions, and so every
gate, are reachability on a subgraph:

- `Circuit.power`: the nets reachable from the panel and mains nets (the panel, its return, the line and the neutral, which
  `roles` of `bench/family.json` names) through the edges of parts that carry the main current. Which pins of a part are such an edge is a fact per kind (`power_pins` in `bench/kinds.json`).
- `panel_side`: the same from the panel and its return, through the primary of each transformer only.
- `series(a, b, kinds)`: a path from `a` to `b` through parts of the given kinds, found breadth first.
- `beside(at, ...)`: the parts across a net and a reachable return.

`complete.py`'s functions (16 in `bench/functions.json`; the contact is asked for the line and for the neutral, and the clamp
for each primary switch, so a design with two primary switches has 18 rows) are each "there is a part of kind K whose terminals are in the reachable sets S and T" for some K,
S, T; for example "a fuse in each line" is: for each of `L` and `N`, the path from the mains terminal to the bridge passes
through a part of kind `fuse`. `small.py`'s rules are reachability through resistors under a threshold (`walk`), or a count of
parts between two given nets. Breadth-first and depth-first search are textbook (Cormen, Leiserson, Rivest and Stein,
*Introduction to Algorithms*, chapter 22 in the 3rd edition).

The Rattle uses the same order of visits as the Python wherever the order shows in the output (findings, `fails`, the first
broken rule).

### The control board's rules, and the electrical reason for each

| Rule | What it checks | Why |
|---|---|---|
| 1 | Each ground pin of a chip reaches a return, or its driver's switched node, through resistors of at most 1 ohm. | A ground that floats gives the chip no reference; its readings and outputs are meaningless. |
| 2 | Each supply pin reaches a regulator's output, the panel, or a diode from one, through at most 100 ohm or a fuse. | An unfed pin leaves the chip off or half on. |
| 3 | A high-side driver's bootstrap capacitor loses at most 1.5 V in a half-cycle of the mains (the gate charge and 1.5 mA). | The upper driver lives from that capacitor while its switch is on; if it sags, the switch leaves full enhancement and heats. |
| 4 | The most that a coil's transistor sees when it lets the coil go is under what its drain stands. | When the transistor lets go, the coil's energy needs a way out. A diode, a varistor or TVS, a resistor, or a resistor and a capacitor all give one, and the rule works out the voltage of each: the supply, plus the drop or the clamp, or `I R + I √(L / C)`. With none, the energy goes into the stray capacitance, which is thousands of volts. Until version 2 the rule asked for a diode. |
| 5, 6 | The current amplifier and each divider keep the ADC's input inside its range at the most that can come, use at least 25 % of the range, rest near mid-scale, and the filter delays the reading by at most 1 degree of 60 Hz. | Clipping loses the reading; a small swing loses resolution to quantisation; a delay shifts the phase the program sees. |
| 7 | The boot pin is held low and nothing pulls it up. | A floating boot pin may start the chip from its bootloader instead of the program. |
| 8 | What leaks through the Y capacitors at 1.1 × the rated voltage stays under 0.5 mA. | That current flows through a person who touches the panel side. |
| 9 | The program's most current is at most what the coil stands at peak, and the longest pulse keeps the transformer's flux under its limit. | Past those the coil or core saturates and the current is limited only by resistance. |
| 10 | Each gate has a pull-down of 1 to 100 kohm to its source, and its series resistor keeps the driver's first current under 6 A and fills the gate in time. | A floating gate turns on by itself from the Miller current; too little resistance overloads the driver; too much slows switching. |
| 11 | The drivers' disable line is pulled to stop while the chip starts, and reaches every driver. | Before the program runs, nothing may switch. |
| 12 | The dead time is at least 300 ns and under the program's own. | Both switches of a leg on at once short the link. |
| 13 | At least 90 nF at each supply pin, and nothing holds reset low. | A chip's supply needs local charge for its switching currents; a reset held low keeps it off. |
| 14 | Each side of the crystal has 8 to 33 pF. | The crystal oscillates at its rated frequency only at its rated load. |
| 15 | A regulator's divider sets 10.5 to 13.5 V. | That is the window of the gate drivers. |
| 16 | The program's waits, thresholds and timers suit the parts they speak of. | A relay must be closed before the program counts on it; a trip threshold must lie between the healthy and the faulty value. |
| 17 | Each order of the program reaches exactly the switch it is named for. | A wrong wire makes the program drive the wrong switch; the trip station's model assumes the right one. |
| 18 | Each reading comes from the net the program takes it for. | Same reason, for inputs. |
| 19 | The voltage that reaches each supply pin is at least its minimum. | Under it the chip browns out. |
| 20 | Drivers of the two primary switches let the phases overlap; drivers of a leg keep its two switches apart. | Overlap is how the interleaved phases work; apart is rule 12. |
| 21 | The most current that the program allows covers the rated power at 0.88 × the rated voltage, and the weld check lasts two cycles. | Under it, the device cannot give its rating at low mains; a shorter check misses a welded contact. |
| 22 | The clamp's resistor takes the leakage energy and the switch stands the clamp's voltage. | Each pulse leaves the leakage inductance's energy, `½ L i²`, to the clamp. |
| 24 | A chip with an enable pin has it pulled up. | Else it never runs. |
| 25 | Each resistor stands its voltage and its heat. Node voltages come from 4000 sweeps of Gauss–Seidel over the resistor network. | Kirchhoff's current law at each node; the sweep converges because the conductance matrix is diagonally dominant. |
| 26 | A diode that fills a store from a winding points at the store. | Reversed, it empties the store into the winding. |
| 23 | Each rule above found something to judge. | A rule that finds nothing says nothing, and that looks like a pass. |

Sources for the rules are the parts' data sheets as the Bench holds them (`bench/types.json`) and standard practice; the 0.5 mA
in rule 8 is the touch current limit for equipment with a plug as the Bench states it (`bench/small.py`'s `PEOPLE`). The
standard that sets it is not named in the Python, and is not checked here.

Kirchhoff's current law is from G. Kirchhoff, "Ueber die Auflösung der Gleichungen, auf welche man bei der Untersuchung der
linearen Vertheilung galvanischer Ströme geführt wird", *Annalen der Physik und Chemie* 72 (1847), 497–508. Convergence of
Gauss–Seidel for a diagonally dominant matrix is in Golub and Van Loan, *Matrix Computations* (any edition, the chapter on
iterative methods).

## How the equivalence was checked

The Python and the Rattle were run on the same devices and their answers compared field by field: same keys in the same order,
the same text, numbers equal or within 1e-12 relative. The devices: `devices/micro-inverter.json`, the ten hand-ins on file
(`bench/reference.json`, `bench/last-night.json` and the `design` of each `results/bench/*.json`, built with `family.build`),
the hand-ins that `bench/test.py` breaks, and the 135 devices of `results/faults/set-*.json`. The script that runs the Python
is kept out of the repository; the result of each run is under "Status".

Python behaviours that the Rattle reproduces on purpose: insertion order of dicts; `None` as a net; `sum` from the left;
`round(x, n)` as an exact half-even rounding of the binary value; `math.degrees(x)` as `x * (180 / π)`; `max(a, b)` as `a`
unless `b > a`; `:g`, `.2f` and `.1%` formatting.

## Making `gates/tests/limits.json`

Every limit of the default profile, in SI units, as `bench/spec.py`'s `limit(key)` gave it: the rules of the specification,
then the Bench's own limits. It was made with the Python line in the file's `about`, and stands as data now that
`bench/spec.py` is retired (21 December 2026). Its Rattle twin prints the same limits:

```sh
bazel-bin/spec/spec limits
```

one a line, sorted by key, with the key and the value in SI units in the first two columns. On 21 December 2026 they were
this file's 54 limits, value for value.

(The file also carries `about` and `profile`, which the `Given` adapter skips because they are not numbers.)

## Status

Checked on 20 December 2026, with the script outside the repository:

| What | Devices | Result |
|---|---|---|
| `complete` and `small` | `devices/micro-inverter.json`, the ten hand-ins on file, four hand-ins that `bench/test.py` breaks | 30 of 30 the same |
| `complete` and `small` | the 135 devices of `results/faults/set-1.json` to `set-3.json` | 270 of 270 the same |
| score, ratios and index | the ten results in `results/bench/` | the same: score exactly, ratios and index within 1e-12 |
| index against the best so far | the three ranked results | the same |
| `least_margin` | the control board check of each of the 15 devices | the same |
| `gates check gates/golden` | 8 of the devices above, with no Python | all the same |

`bazel test //gates:test` runs the crate's `#[test]` functions. `bazel build //gates/cli:gates_cli` checks the proofs.

## Proofs

| Where | What | Proved |
|---|---|---|
| `specs/Score.antt` | Over the reals: a failed gate scores 0; otherwise the score is c × exp(Σ w ln r), where c is what the safety rows leave; the reference scores 1 for any weights; the score never falls when one or more figures improve, with non-negative weights and c. | Yes, in AnTT against the `reals` library (`exp_mono`, `exp_reflects`, `exp-log`, `log-exp`, `mul_mono`, `add_mono`). |
| `src/gate.rt` | `decide(passed, value)` returns `value` when every gate held and positive zero when one failed, on binary64. | Yes (`proofs/Lib.antt`). |
| `src/*.rs` | Rattle's Rust dialect: the build proves each function safe (no out-of-bounds index, no overflow) but states nothing about what it returns. | Safety only. |

## Not done yet

1. **The drivers' and supplies' pin names, and the thresholds in each rule** (above). The nets, the chip's pins and the types
   are read from data since 21 December 2026. The way for the rest: a function role on each pin of a type (which pin of a chip
   is its ground, its supply, its dead time, its enable), each rule's limit as a named row, and `small.rs`
   reading them, checked as above.
2. **The float code against the real-number score.** `src/score.rs` computes the index in binary64. To prove it refines
   `specs/Score.antt` needs an error bound for `f64` `ln` and `exp` (Rattle's core rounds them within a part in 2^52 of the
   value, `rattle/examples/rounding/README.md`), the bound carried through the sum, and either a proof that rounding to four
   places absorbs it or a statement of the score as an interval. The ray tracer in `rattle/examples/ray_tracer` does this kind
   of proof for its own formula.
3. **The gates as graph properties.** `complete` and `small` are proved safe, not correct. The way: a model of a `Circuit` in
   AnTT (nets, parts, and the edge relation that `power_pins` gives), a proof that `walk` and `cut` compute the
   reflexive-transitive closure of the edges they are given, then each function of `complete` as a statement about that closure.
   The proofs would move `complete.rs` to plain Rattle (`.rt`).
4. **Callers.** Done on 21 December 2026. The engine runs the gates for a hand-in, `classspec/` for its builds, and the
   stages run in Rattle. `bench/complete.py` was retired that day, and `bench/small.py` with the full run's Python, once the
   circuit stations' `small` had matched it on a full run.
5. **The order of a Python set.** `small.py` relaxes the resistor network over a Python set of nets, whose order depends on the
   hash seed. The answers were the same under seeds 1, 2 and 3 after rounding to four places, and the Rattle uses one fixed
   order. A change to the rule that makes the order matter would show only as a difference past the fourth place.
