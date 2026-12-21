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
- Isolation is a question of connected components, over the hand-in's parts. A relay or a choke joins the two nets of each of its contacts or windings; a core joins the ends of each winding, but not one winding to the other; a Y capacitor joins nothing; every other part joins all the nets of its pins but its drive pins. The panel's nets have to end in other classes than the mains' nets. The classes are kept with a union-find (`wires.rs`).
- The board's parts are kept under marked names (`J1_B`), and a hand-in's net that has the name of one of the board's inner nets gets a mark too (`_OWN`). The marks are in `bench/family.json`.

**The figures for the decks.** A catalogue part becomes a type of the device file with the model figures that the decks ask for. A switch's output capacitance is taken from its sheet's voltage to 0 V by C(0) = C(V)·√(1 + V/φ), with φ = 1.3 V. A diode's drop becomes a knee and a slope. A wound core's resistance follows from its window A, its turns N and the length ℓ of a turn: R = ρ·N·ℓ / (k·A/2/N) · s, with the copper's resistivity ρ = 2.3e-8 ohm·m (the Python's comment says at 100 °C), the fill k = 0.3 and a skin factor s = 1.5. All these numbers are in `bench/family.json`'s `builder` block. They are the Python Bench's models, carried over unchanged. Two notes on where they come from, neither checked for this port:

- C(V) ∝ 1/√(1 + V/φ) is the textbook model of an abrupt p-n junction's depletion capacitance, as in Sze's *Physics of Semiconductor Devices* [not checked here]. A power MOSFET's C_oss falls faster than that over its first tens of volts, so the 0 V figure is a rough one.
- 2.3e-8 ohm·m agrees with copper's 1.72e-8 ohm·m at 20 °C, rising about 0.39 % a degree, at 100 °C [not checked here].

**A promise, with a proof.** `src/holds.rt` is plain Rattle, with a contract: if `holds(device, hand_in, board)` says true, the device holds each part that the hand-in kept, and each of its parts is the hand-in's or the board's (`specs/Lib.antt`, `Holds`). `build` runs it on each device that it returns. Writing this contract found a fault, in Python's builder too: a hand-in part named `J1_B` took the place of the board's panel terminal `J1`, and the device was built without it. The brief asks for names of letters and digits, so the Rattle builder now refuses such a name with the brief's sentence. That is the one place where it parts from the Python on purpose.

## Equal to the Python

Two scripts compare the builders. They are outside the repository, as the task asked, in the session's scratchpad: `compare.py` (for `build`), `compare_derive.py` (for `derive`) and `make_cases.py`. For each input they run Python and this builder and compare device files as JSON after parsing (every key, every list item, numbers to 1e-12 relative) and refusals as the same sentences in the same order.

| What | How many | Differ |
| --- | --- | --- |
| Hand-ins on file: `bench/reference.json`, `bench/last-night.json`, each `results/bench/*.json` with a design | 12, all built | 0 |
| Hand-ins made to break each rule, or to keep the rules in odd ways (amounts as numbers, lists, objects, bad units; names; controls; senses; gate parts; and the cases of `bench/test.py`) | 84: 56 refused, 28 built | 0 |
| `derive` on the reference device, the 12 built hand-ins and 133 devices with the planted faults of `bench/faults/` | 146: 136 derived, 10 refused by both | 0 |

The device files of the reference and last night's hand-in are equal to Python's byte for byte, in the same key order. A check of the comparison itself: a changed amount, a number off by 1e-11 and a missing net each show as a difference.

The tests in `tests/lib.rs` need no Python. `tests/given/` is a copy of the data files as they were when the builders were shown equal. `tests/golden/` holds the device files that Python built then, and what its `derive` made of the reference device. `tests/cases.json` holds the 84 cases as edits on the reference hand-in, with what Python said of each: its refusals, or the names of the device's parts. The tests also check that each refusal quotes a line that is in the brief word for word, and that only the three named below quote none.

```
bazel test //family:test
```

## What the port found

These are left as they are, so that the builders stay equal, except the first.

- A hand-in part named as a marked board part (`J1_B`) replaced that board part. Fixed here; Python still has it.
- The builder enforces rules that the brief doesn't state: a part has no pin alone on a net (`alone`), no current path with both ends on one net (`both_ends`), and each power net reaches the panel or the mains (`reach`). The same holds for the longest names (12 characters for a part, 16 for a net), and the limits on `ohms` of a resistor or shunt, `volts` of a ceramic and the turns and inductance of a core.
- The brief asks for names of letters and digits; the builder takes underscores too.
- The ranges of the controls in `%` print oddly: `gain` says "0 % to 40 %" where the brief says 0 to 4000 %, and `push` prints its top as "50 m%".
- The brief says the bridge has "two alike" switches beside each other at a place; the builder doesn't check that they are alike.
- `derive` refuses each built hand-in, in both languages: a catalogue coil's type has no `value` figure. It works on the reference device only.

## Not done yet

FILLED IN AFTER THE BUILD.
