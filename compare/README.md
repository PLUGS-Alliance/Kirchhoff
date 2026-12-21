# compare

bench/compare.py in Rattle: does this folder's netlist agree with the circuit check's? Both get the same orders, those
of the control code in the trip station, and the two sets of figures are laid side by side.

    bazel-bin/compare/compare DEVICE.json FOLDER-OF-THE-CIRCUIT-STATION OUT

It reads the circuit check's deck (steady.cir) for its gate drives and the mains' angle, writes this folder's deck with
those orders (//circuit_stations), has ngspice solve it through //solver:docker unless OUT/compare.raw is there, and
writes OUT/compare.json and prints the figures, as compare.py does.

## Where the facts are

bench/compare.json holds what compare.py held as literals: the run's end (0.025 s), when it starts to record
(0.00833333333 s), its step (5e-08 s), the deck's title and name, the files it reads and writes, the figures of
losses.json that are not a part's loss, the kinds of part it sums, the stresses it prints and how many decks at once.
compare.py reads it. The circuit facts and the solver are engine/engine.json's `adapters.circuit` and
`adapters.solver`.

## Tactical calls

- **The `.tran` line.** //circuit_stations' `Deck::text` records from 0; compare.py records from 0.00833333333 s. The
  port writes the deck's text and puts the `.tran` line with the record's start in place of the plain one, written by
  the same `g` that bench/deck.py's `.9g` is.
- **The regular expressions are read by hand** (`blocks`, `gate`, `angle`, `switch`), each tested against Python's `re`
  on the circuit check's deck of a quick run and on made-up lines. `\d` is taken as ASCII digits.

## What is proved, and what is only checked

Nothing has a contract of its own: the core is proved memory-safe, the binary calls C through //run. Checked by
`bazel test //compare/core:all`, and against compare.py on the circuit folder of a quick run:

- The same ngspice answer given to both (OUT/compare.raw there): the same printed lines, and compare.json the same
  byte for byte.
- Each solving the deck with Docker: compare.cir the same byte for byte, the same `docker run` command, compare.raw the
  same but for ngspice's date line, the same printed lines, compare.json the same as parsed JSON but for `seconds`.
- compare.py before and after it read bench/compare.json: the same printed lines and figures.

## Not done yet

- The deck's comparison covers one design, the micro-inverter of the quick run.
