# The family's builder, in Rattle

A model hands in a design of the micro-inverter family as JSON: a list of catalogue parts and the nets that each part joins (`bench/brief.md` tells it how). This crate checks the hand-in against the family's rules and builds a whole device file from it, by adding the given control board of the family's reference device. The twin's rooms and the Bench's stations read that file. A hand-in that breaks a rule gets no device file. It gets refusals instead, each a sentence that names the part and the rule, such as "Q3.S has to be on PGND, where its driver stands".

It is a port of `bench/family.py`'s `build` to Rattle's Rust dialect, and it gives the same device files and the same refusals (see "Equal to the Python" below).

```
bazel run //family:build -- HAND-IN.json OUT.json [ROOT]
```

It writes `OUT.json` and exits with 0, or prints each refusal on a line and exits with 1. It exits with 2 if a data file lacks something it needs. `ROOT` is the repository's folder; without it, the folder `bazel run` was called from.

## How it is built

**Code holds methods, files hold facts** (`DATA-MODEL.md`). No designator, net name, pin name, limit or figure is written in the code. They come from:

| File | What the builder reads in it |
| --- | --- |
| `bench/family.json` | the given nets, phases, gates and coils; each kind's pins; the kinds offered; the control numbers and their ranges; the board's parts; and three blocks added for this port: `roles` (which given net plays which part in a rule: the panel, its return, the blades, the link and its returns, the two halves of the bridge, the drive pins), `builder` (the limits on amounts, the figures given to catalogue parts, the floors of the sums) and `refusals` (each sentence, with the line of the brief that states its rule) |
| `bench/kinds.json` | what each type of part is |
| `family/pins.json` | which pins carry each kind's main current. A stand-in until `bench/kinds.json` holds them (another session is moving them there); the builder reads it in one place |
| `bench/catalogue/parts.json` | the parts a hand-in may use, with their figures |
| `devices/micro-inverter.json` | the reference device, whose board every hand-in keeps |

**A pure core behind a port.** `build(&data, &hand_in)` (`src/build.rs`) is a function from data to a device file or a list of refusals. It reads no file. `Given` holds the files as JSON, and `main/main.rs` is the adapter that reads them from disk. A test gives them in place. This is the ports-and-adapters pattern that `DATA-MODEL.md` names.

**A netlist is a graph.** Parts are edges between nets, and the rules are properties of that graph:

- A part kind's current-carrying pins come in pairs, from the order of its pins in `bench/family.json` with the drive pins left out (a switch's drain then its source; a core's primary, panel pin first, then its secondary). A pair on one net is a short ("has both ends on").
- A net with one pin on it is open ("is alone on").
- The nets that the main current can reach from the panel and the mains are found by growing a set until it stops growing (`Circuit::reached`). A powered net that only resistors reach is inside a divider.
- Whether the bridge's halves lead to the blades is a search for a path through coils, chokes, fuses and relays (`Circuit::leads`, breadth-first).
- Isolation is a question of connected components: every part but a core, a Y capacitor, a relay or a choke joins all its pins' nets into one class; a relay or a choke joins each of its pairs; a core joins each winding's ends but not one winding to the other. The panel's nets must end in other classes than the mains' nets. The classes are kept with a union-find (`wires.rs`).

**The figures for the decks.** A catalogue part becomes a type of the device file with the model figures that the decks ask for: a switch's output capacitance is taken from its sheet's voltage to 0 V by C(0) = C(V)·√(1 + V/φ), with φ = 1.3 V from the family file; a diode's drop becomes a knee and a slope; a wound core's resistance follows from its window, its turns and the length of a turn, R = ρ·N·ℓ / (k·A/2/N)·s, with the copper's resistivity ρ, the fill k and the skin factor s from the family file. These are the Python Bench's models, carried over unchanged, and the README of each source names where they come from. The square-root law for a switch's output capacitance is the usual model of an abrupt junction's capacitance against its reverse voltage [unchecked here: no source was read for this port].

## Equal to the Python

The check is a script outside the repository, as the task asked (`compare.py` and `make_cases.py` in the session's scratchpad). For each hand-in it runs `family.build` in Python and this builder, then compares: device files as JSON after parsing, numbers to 1e-12 relative, every key and every list item; refusals as the same sentences in the same order.

FILLED IN BELOW AFTER THE RUN.

The golden tests in `src/tests.rs` need no Python. `tests/given/` is a copy of the five data files as they were when the two builders were shown equal; `tests/golden/` holds the device files built then; `tests/cases.json` holds hand-ins that break each rule and the sentences that refuse them.

## Not done yet

FILLED IN BELOW.
