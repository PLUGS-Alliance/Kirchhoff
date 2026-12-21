# viewer_build

The viewer's builder in Rattle: a port of `viewer/build.py`, `model.py`, `sheet.py` and `symbols.py`. It writes the
same `page.html` as the Python, byte for byte.

    bazel run //viewer_build:viewer_build_cli -- devices/micro-inverter.json results/micro-inverter out.html [--check] [--sheets DIR] [--commit TEXT]
    bazel run //viewer_build:viewer_check [-- DEVICE.json RESULTS_DIR]
    bazel test //viewer_build:test //viewer_build:golden_test //viewer_build:live_test

It replaced the Python on 21 December 2026: `viewer/build.py`, `model.py`, `sheet.py`, `symbols.py` and `test.py`
are deleted, and every caller calls this. Their last version is in git's history.

## How it is built

- `src/` is the core. It is pure: it reads files, asks for the specification and asks git for a commit only through
  the `World` port (`src/lib.rs`).
  - `model.rs` is model.py.
  - `sheet.rs` is sheet.py.
  - `symbols.rs` is symbols.py.
  - `page.rs` is build.py's `make` and `check`.
  - `py.rs` holds Python's own rules: str methods, `format`, floor division, round half to even, `==` on JSON, and
    `json.dumps` as the page writes it.
  - `checks.rs` holds the checks of viewer/test.py that read the model.
- `disk/lib.rs` is the adapter. It serves the files through the standard library, the pinned specification through
  `//spec/pinned`, and git through `//run`. The papers' command line uses it too.
- `cli/viewer_build.rs` is build.py's command line. It takes the same arguments, prints the same line and gives the
  same exit codes. `cli/viewer_check.rs` is viewer/test.py: every check of it, on the live files, in its order and
  with its lines. `cli/factory.rs` lays the board beside the factory's Gerber and drill files, and `cli/contrast.rs`
  reads the page's colours.
- Its regular expressions are Python's, through `//pyre`.
- Its JSON is Python's, through `//pyjson`: ints stay apart from floats, and a float is written as `repr` writes it.

## What stays in HTML, CSS and JavaScript, and why

These files stay as they are, because a browser runs only HTML, CSS and JavaScript:

- `page.html`
- `style.css`
- `app.js`
- `solid.js`
- `scores.js`
- `look.mjs`

The builder reads them and fills the page's holes. It changes nothing in them.

## The facts

Every word, figure, pattern and file name that the builders wrote as a literal is in `viewer/viewer.json`. The Python
read that file too. Commits 0ee68eb and db8c334 moved them there, and the Python's output did not change.

The builders write no colour. The page's colours are CSS custom properties in `style.css`, which the page uses as they
are. This repository has no brand tokens file.

## Equal, and how that was checked

The Rattle builder and the Python were each run with `--commit test`, and their pages were compared with `cmp`. They
are the same, byte for byte, in each of these cases:

- The device on its results. This page includes the stamp. Run without `--commit`, the two give the same git commit
  too.
- Seven scenarios made from the device. They are the same as viewer/test.py's:
  - whole
  - copied
  - odd: a part of a type nobody has seen, on a net nobody has seen
  - bare: no hints for the schematic
  - fewer: 12 parts fewer
  - early: no board and no results
  - fixture: the made-up findings.json
- The device on every other folder under `results/`. That is 14 folders, such as the stages and the bench.

`--check` gives the same answer as the Python's on each of these:

- a page in step
- a page changed by hand
- a page that isn't there

The scripts that did this are outside the repository, as the brief asked.

The golden tests (`tests/`) keep part of this check in the repository:

- `tests/given/` is a small world cut from the micro-inverter: 25 of its parts and the nets they join. It also holds a
  board log with a connect, a nested edit, a part that is gone and two removes, and the real verdicts.txt and papers.
- `tests/golden/` is what viewer/model.py made of that world in four cases, as the page holds it, with the sums of
  the files it read.
- The device in `given/` was composed with the specification beforehand. The tests therefore need no specification,
  no Python and no git.
- These goldens were made by a script that cuts the world and runs the Python on it. The script stays outside the
  repository.

## viewer/test.py

`viewer_check` holds every check that viewer/test.py made, and `//viewer_build:live_test` runs it under `bazel test`
on the files in the tree: the device file and its last run, the viewer's own files and this builder's sources. The
root's `BUILD.bazel` names those files, since no folder under `results/` has a BUILD file, and `live.bzl` runs a
checker with them at their paths in the tree.

On 21 December 2026, before test.py was deleted, the two printed the same 29 lines on the live files, but for the
box's line, which names `papers_build` where test.py named `papers/build.py`. A fault was then planted in a copy of
the run, one at a time, and both were run on it. Each printed the same lines as the other:

| Fault planted | The check that failed, in both |
| --- | --- |
| A pad's opening in `F_Mask.gbr` moved 0.5 mm | every pad stands where the solder mask opens, at its size |
| A track's line taken out of `F_Cu.gbr` | the front copper is the copper in F_Cu.gbr |
| A flash taken out of `B_Cu.gbr` | the back copper is the copper in B_Cu.gbr |
| A hole taken out of the drill file | every hole is a hole of the drill file |
| `--ink-muted` made light in `style.css` | the page's text reads at 4.5 to 1 or better in both themes |
| The dark theme's link differs by the system's choice and the reader's, with the light ink kept | the same |

No other check failed in either.

The golden test (`golden_test`) also holds these checks on the 25-part world in `tests/given/`, which needs no
results folder:

- what the page lacks of the device file
- what the schematic joins, wire by wire
- what lies on what in the schematic
- which parts are off the board
- that each figure stands in the file it names
- that each figure names a part or net that is there
- that the scores, the materials and the box are those of the run
- that the page asks the network for nothing
- that the page holds no home path and no address of a person
- the same inputs give the same bytes
- `check` passes a page in step
- `check` catches a page changed by hand, a changed device file, and a change to this builder's sources

The checks of the board beside the factory's files, of what each track ends on, of the colours and of the page's size
need the whole run, so they are in `live_test` only.

No check of the viewer needs a browser except `look.mjs`, which stays in JavaScript.

## What is proved

`//page_safe` is proved (`page_safe/specs/Lib.antt`):

- The words that the page puts in its HTML hold no `<`, `>` or `"`: the title, the rating, and the blocks' names and
  sentences. So no word of a device file can open a tag or end an attribute.
- The model's JSON holds no `<`. So no text in it can end the `<script>` that holds it.
- findings.json never makes a station's verdict better. The verdict that stays is at least as bad as either.

`page.rs` and `model.rs` call these functions. The rest of the core is Rattle with the compiler's own memory-safety
theorem. Its promises of fidelity to the Python are tested, not proved.

These are not proved yet:

- that each part is in one block of the schematic
- that the share of a limit is worked out as the Python works it
- that a figure is copied and never worked out again

The golden tests and the byte-for-byte runs check them.

## Tactical calls

- **The router's costs and the symbols' geometry stay in `sheet.rs` and `symbols.rs`.** These are the method of the
  drawing, not facts about the device. They stayed in sheet.py and symbols.py too. The type's widths, sizes and words
  are in viewer.json.
- **The stamp keys each sum by the file's path from the repository's root** (21 December 2026), in the Python and
  here alike.
  - Until then both keyed each sum by the file's name alone. The device file, the specification's limits for it and
    the schematic's hints are all named `micro-inverter.json`, so the last one read won, the device file's own sum never
    reached the stamp, and `--check` caught a changed device file only as a page "changed by hand".
  - A file outside the repository, such as a results folder in a temporary folder, is still keyed by its name alone, so
    that no folder of the machine is on the page.
  - The stamp leaves out the viewer's own files (`viewer.json`'s `own`) by their exact names. It used to leave out every
    name that starts with `viewer/`; with paths, that would have dropped the schematic's hints in `viewer/sheets/`.
  - Every page's stamp hash changed once, and its list of files now shows paths. The golden sums in `tests/golden/`
    were made again with viewer/build.py's `Inputs` and viewer/model.py on the given world, with `/w` as the root; each
    old sum is still there, and the device file's sum is there besides.
- **The stamp sums this builder's sources as the viewer's own files** (`viewer.json`'s `own`, 21 December 2026).
  `own` names each file from the repository's root: the page's files in `viewer/` and `src/*.rs` here. Until the
  Python was retired it named the Python builders, so that a page from either builder was in step with the other's
  `--check`. Every page's stamp hash changed once more. `src/` holds every line that decides the page's bytes; the
  command line and the adapter only pass files through.
- **A station's verdict from findings.json is kept as the file gives it, even when it is none of "pass", "fail" and
  "not run".** The Python does the same. An early draft of the port wrote "not run" there, and that was corrected.
- **`\d` and `\w` read ASCII in `//pyre`, and Unicode in Python.** The device files and results are ASCII where these
  patterns read them, so the outputs are the same.
- **cos and sin are Rattle's almost-nearest ones.** On the 17 angles that the symbols' arcs take, they give CPython's
  bits, and `tests.rs` checks each one.
- **The golden crate and the command lines are not proved.** The command lines call C through `//run`. The golden
  crate is test code that holds strings of up to 42 kB. The core is proved.
- **The adapter is a library of its own** (`:disk`), so that the viewer's and the papers' command lines share one.

## Build times

These were measured on this machine with `--jobs=4`:

| Step | Time |
| --- | --- |
| Build of the core, with its theorem, from cold | 3 m 16 s |
| Build of the command line, after the core | 27 s |
| Tests, after a change to the core | 3 m 05 s to 3 m 25 s |

A run on the device:

| Builder | Time |
| --- | --- |
| Rattle | 0.57 s |
| Python | 4.4 s |
