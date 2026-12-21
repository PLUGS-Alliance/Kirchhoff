# faults

The planted faults in Rattle. They took the place of `bench/faults/faults.py` on 21 December 2026. A model that hasn't seen the stations plants faults and sound
changes in the design; another model judges each one without the answers; the stations judge each one; and the tally
counts misses and false alarms where the planter and the reviewer agree.

| Target | What it is |
|---|---|
| `//faults` | The core, pure: it takes the files' contents and returns what faults.py writes and prints. |
| `//faults:cli` | The command line for `plant`, `review` and `tell`, reading and writing the files that faults.py does. |
| `//faults:test` | The core's tests on small devices made in `src/tests.rs`. |
| `//faults:golden_test` | Golden tests on the kept sets, which need no Python and no model (`tests/lib.rs`), and bench/test.py's `a_planted_number_keeps_its_source`. |

The facts come from the class's faults file (`files.faults` in its class file; `bench/faults/faults.json` for the
micro-inverter), which faults.py read too: the device, the brief's markers, the
headings and groups a model is shown, how each edit is made, the reviewer's seed and salt, and the tally's words.

## What is proved

`src/changed.rt` is a check, proved in AnTT to mean its specification (`specs/Lib.antt`, `Exactly`). A device is read
as its leaves, key and value (`src/flat.rs`). When `exactly(before, after, area, wanted)` says yes:

- every leaf of the device before the edit whose key is outside the edit's area is in the device after it, with the
  same value, and the other way round (`Kept` both ways);
- every leaf after the edit whose key is in the area is one of the leaves the row names (`Within`);
- every leaf the row names is in the device after the edit (`Each`).

So the edit changed exactly what its row says, and nothing else. The area and the wanted leaves are worked out from the
device before the edit and the edit alone (`flat::area`), never from the device after it. `apply` runs the check after
each edit and after the last step, which gives each new net the figures of the net that a resistor joins it to; a
device that fails it is refused as `Broken`. This is the certifying pattern of `family/src/holds.rt`: the code that
makes the edit is unproved Rust, and the proved check stands between it and every output.

A planted bug shows it works: an `apply` that also set a part's tolerance on each value edit was refused, with
"changed other than it says", on the kept changes that edit a value, and the golden test failed. Taken out, it passes.

What is not proved: that `flat::area` reads a row as faults.py means it (that is shown by the golden tests, below), and
`flat::leaves` itself. A key is its steps joined by NUL; a name that holds a NUL is refused, so a key stands for one path.

## What is equal, and how it was checked

- **Each faulted device.** For the 135 changes of the three kept sets and 21 odd edits (each refusal, unhashable and
  missing keys, two edits, two new nets, an empty list), `apply` gives the Python's device byte for byte
  (`json.dumps(indent=1)`), or the Python's error, `ValueError: there is no part R999` and so on. The golden tests hold
  the sha256 of each. The device is `devices/micro-inverter.json`. faults.py reads the file composed with the
  specification, which adds `rules` and `graded_against` and changes `profiles`; on the 156 cases `apply` gives the same
  result on both, outside those three keys, and `design()` is the same text.
- **What a model is shown.** The design, the requirements, the plant prompt, the plant prompt beside sets 1 and 2, and
  the reviewer's prompt and order for each set: sha256 equal to the Python's.
- **The kept files.** `planted*.json` rebuilt from `planted-answer*.json`, and `review*.json` from `review-answer*.json`
  and `shown.json`, are the kept files byte for byte, for all three sets. Each kept tally, `results/faults/set-N.json`,
  made again from the verdicts it lists, is the kept file byte for byte and prints what the Python printed.
- **The command line.** A script kept outside the repository ran faults.py and `//faults:cli` on two
  clean copies of the committed tree with a stand-in model that prints a kept answer: `plant --set 2 --beside 1`,
  `review --set 2` and `tell OUT --set 2`. The prompts each side sent, every file each wrote and every line each printed
  are the same. On 21 December 2026, before faults.py went, `tell` was run again in both languages on each kept set,
  from the verdicts each tally lists: the same printout, the same `result.json`, and each the kept tally byte for byte.

## Calls I made, and why

- **The reviewer's order is drawn with draw/.** faults.py used Python's `random.Random(seed).shuffle`. It now does the
  same Fisher-Yates walk with draw/'s `below(i + 1)` from the seed 20261220 and the salt "review", in both languages.
  The kept reviews were shown in the old order, so the order each was shown is kept in `bench/faults/shown.json`, and
  faults.py reads an answer back by the names in that file. The kept planted and review files are unchanged; a new
  review will be shown a different order than the old code would have drawn.
- **Literals moved to `bench/faults/faults.json`.** Every figure and word that faults.py used is read from there now,
  with its outputs unchanged (150 cases, old and new code, `diff -r` identical).
- **`run` is not ported, and faults.py went without it.** It put each change through `score.judge`, the twin and
  ngspice. It had not worked since bench/stations.py lost `SHARES` (29273fd), so the retirement took nothing that
  worked. The engine (`//engine:grade`) now judges a device through the stations; a `run` that calls it, with
  `apply`'s device and the verdict file's shape, is the next step. The CLI says so and stops.
- **The CLI reads the device file as it is, not the composed file.** Composing is the Specification port's (spec/); the design a model is
  shown and every edit are the same on both (checked on 156 cases), and only `run` needs the composed file.
- **Errors are Python's.** `Refused` carries `ValueError`, `KeyError` (printed as the key's `repr`), `TypeError` and
  `AttributeError`, so `plant` prints the same "cannot be made" lines and stops where Python would stop.
- **Golden files in pieces.** Rattle can't yet prove a function that holds a string of much more than 48 kB, so the
  device and the cases are kept in pieces of at most 30 kB, joined by the `joined!` macro.

## Not done yet

- `run` (above).
- A proof that `flat::area` matches the rows; today it is shown on the 156 cases.
