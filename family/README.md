# The family's builder, in Rattle

A model hands in a design of the micro-inverter family as JSON: a list of catalogue parts and the nets that each part joins (`bench/brief.md` tells it how). This crate checks the hand-in against the family's rules and builds a whole device file from it, by adding the given control board of the family's reference device. The twin's stations and the Bench's stations read that file. A hand-in that breaks a rule gets no device file. It gets refusals instead, each a sentence that names the part and the rule, such as "Q3.S has to be on PGND, where its driver stands".

It is a port of `bench/family.py`'s `build` and `derive` to Rattle, mostly in its Rust dialect, and it gives the same device files and the same refusals (see "Equal to the Python" below).

```
bazel run //family:build -- HAND-IN.json OUT.json [ROOT]
bazel run //family:build -- --derive DEVICE.json OUT.json [ROOT]
```

The first writes `OUT.json` and exits with 0, or prints each refusal on a line and exits with 1. It exits with 2 if a data file lacks something it needs. `ROOT` is the repository's folder; without it, the folder `bazel run` was called from. `--derive` writes a device file whose sums (the link, the store, the filter, the dividers of the senses) follow from its parts, as `family.derive` does.

## How it is built

**Code holds methods, files hold facts** (`DATA-MODEL.md`). No designator, net name, pin name, limit or figure is written in the code. They come from:

| File | What the builder reads in it |
| --- | --- |
| `bench/family.json` | the given nets, phases, gates and coils; each kind's pins; the kinds offered; the control numbers and their ranges; the board's parts; and three blocks added for this port: `roles` (which given net plays which part in a rule: the panel, its return, the blades, the link and its returns, the two halves of the bridge, the drive pins), `builder` (the limits on amounts, the figures given to catalogue parts, the floors of the sums) and `refusals` (each sentence, with the line of the brief that states its rule). `board.drive_ground`, `board.chip`, `sense.current`, `sense.heat` and `reference_types` are for gates/ (its `roles.rs`); the builder doesn't read them |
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

## What is proved

The whole crate builds with a verdict: Rattle's prover checks that no part of it has undefined behaviour, in the Rust dialect too. Two modules are plain Rattle, with contracts in `specs/Lib.antt` and proofs in `proofs/`:

- **`src/holds.rt`, what the device holds.** If `holds(device, hand_in, board)` says true, the device holds each part that the hand-in kept, and each of its parts is the hand-in's or one of the board's listed parts (`Holds`). `build` runs it on each device that it returns. Writing this contract found a fault, in Python's builder too: a hand-in part named `J1_B` took the place of the board's panel terminal `J1`, and the device was built without it. The brief asks for names of letters and digits, so the Rattle builder now refuses such a name with the brief's sentence. That is the one place where it parts from the Python on purpose.
- **`src/apart.rt`, the isolation rule.** If `apart(count, joins, from, to)` says true, no way through the joins leads from a net of `from` to a net of `to` (`Apart`). The isolation rule asks it of the panel's nets and the mains' nets, where each hand-in part gives joins as `roles` in `bench/family.json` says. It marks the nets that the first set reaches, round after round, until a round marks nothing. Then the marks agree across every join (`Closed`), so by induction along a way they agree at its two ends (`alike_along`, `proofs/Apart.antt`); a net of `from` is marked and a net of `to` is not, so no way joins them. It replaces the union-find, which gave the same answers on every case.

Both proofs are of soundness: a true answer means what the spec says. That `holds` and `apart` say true whenever the spec holds is tested, not proved.

A third promise is checked by a test, as it is about data and not code: each refusal quotes a line of `bench/brief.md` that states its rule, and the line is in the brief word for word (`tests/lib.rs`, `brief`).

## Equal to the Python

Two scripts compare the builders. They are outside the repository, as the task asked, in the session's scratchpad: `compare.py` (for `build`), `compare_derive.py` (for `derive`) and `make_cases.py`. For each input they run Python and this builder and compare device files as JSON after parsing (every key, every list item, numbers to 1e-12 relative) and refusals as the same sentences in the same order.

| What | How many | Differ |
| --- | --- | --- |
| Hand-ins on file: `bench/reference.json`, `bench/last-night.json`, each `results/bench/*.json` with a design | 12, all built | 0 |
| Hand-ins made to break each rule, or to keep the rules in odd ways (amounts as numbers, lists, objects, bad units; names; controls; senses; gate parts; twelve ways across the isolation barrier or not; and the cases of `bench/test.py`) | 94: 64 refused, 30 built | 0 |
| `derive` on the reference device, the built hand-ins (10 distinct) and 135 devices with the planted faults of `bench/faults/` | 146: 136 derived, the 10 built hand-ins refused by both | 0 |

The device files of the reference and last night's hand-in are equal to Python's byte for byte, in the same key order. A check of the comparison itself: a changed amount, a number off by 1e-11 and a missing net each show as a difference.

The tests in `tests/lib.rs` need no Python. `tests/given/` is a copy of the data files as they were when the builders were shown equal. `tests/golden/` holds the device files that Python built then, and what its `derive` made of the reference device. `tests/cases.json` holds the 94 cases as edits on the reference hand-in, with what Python said of each: its refusals, or the names of the device's parts. The tests also check that each refusal quotes a line that is in the brief word for word, and that only the three named below quote none.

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

What a stranger would need to build or prove next, roughly in order of what it buys:

1. **Tie the proofs to the device file.** `holds` and `apart` are proved, but the code that gives them their lists (the names of the device's parts, the joins of each part) is in the Rust dialect, which has no contracts. To prove "if `build` returns a device, it holds the hand-in's parts and only the board's besides", `json::Json` needs a model in AnTT (an object as a list of keys and values), and the end of `build` and `wires::isolation` need to move into `.rt` with contracts over it.
2. **Prove that the checks are complete.** That `apart` says true whenever the nets are apart needs a bound on the rounds: each round that marks something marks a new net, so `count` rounds reach the fixed point. The proof is a measure (the number of unmarked nets) over the round loop.
3. **State the other rules as properties of the graph.** Each refusal of `wires.rs` (open pins, shorted pairs, reach from the panel and the mains, the bridge's halves and their way to the blades, the shunt) is a property of the netlist graph that can be written in AnTT the way `Apart` is, and then proved of its check. `reach` is a closure like `apart`'s marks; the halves' way to the blades is a path search with a restricted set of kinds; open pins and shorts are counts. The circuit crate's `Route` and `Along` (circuit/specs/Lib.antt) are the same idea and could be shared.
4. **Prove the number formats.** `py.rs` writes numbers as Python's `%g` and `repr` do, and reads amounts as `deck.si` does. They are tested on every case, not proved. A proof needs a spec of Python's formats in AnTT; Rattle's own float printing is shortest round-trip, which `repr` relies on.
5. **Read the pins from `bench/kinds.json`.** `family/pins.json` stood in for bench/deck.py's `ends` and `joins`. `bench/kinds.json`'s `power_pins` holds them now, the same `ends` and `joins`, and deck.py went on 21 December 2026; pins.json also holds `joins_by_ends`, `types_by_ends` and `types_without`, which kinds.json doesn't. The builder reads it in one place (`data.rs`, `read_pins`).
6. **Move the callers.** Done on 21 December 2026. The callers of Python's `family.build` and `family.derive` (`bench/score.py`, `bench/ask.py`, `bench/test.py`, `bench/classspec.py`, `bench/faults/faults.py` and the stages) were retired, and their twins call this crate: the engine's builder, `classspec/`, `faults/` and `lifecycle/`. `bench/family.py` was retired the same day, after `//family:build` gave the same device file or the same refusal on 42 hand-ins that build (the reference, last night and the kept designs, and the cases of `tests/cases.json` that build), 64 that are refused, and `--derive` on 136 devices (the reference device, the built hand-ins, and each change of the three fault sets); 10 more that both refuse to derive.
7. **Names in the code.** Kind names (`res`, `cap`, `coil`, `fet-low` and the like) are still written in `build.rs`, `circuit.rs` and `wires.rs` where a rule is about one kind. They are the family's vocabulary more than its facts, but a rule table in `bench/family.json` could hold them.
8. **The models behind the figures.** The square-root law for a switch's output capacitance, the knee and slope of a diode, and the winding resistance from the window are the Python Bench's first-order models, with figures from the family file. Each needs a source checked against a data sheet before the decks lean on it.

## Building

| What | Time |
| --- | --- |
| First Bazel build of the library on this machine (Rattle's `core` theorem, shared with other sessions) | 54 min, at a load of 45 to 95 on 20 cores |
| `bazel test //family:build //family:test` after a change to `family/` | 1 to 2 min |
| A proof trial of the crate outside Bazel, on a library another worktree built | 10 s for one module, 45 s for the crate |
| An unproved compile of the crate outside Bazel | under 1 s |
| One build of a hand-in, proved binary | 0.04 s |
