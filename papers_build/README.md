# papers_build

The papers' builder in Rattle: a port of `papers/build.py`. It writes the same files to `RESULTS_DIR/papers`, byte
for byte:

- `box.svg`
- `label.svg`
- `declaration.md`
- `guide.md`
- `box.json`

    bazel run //papers_build:papers_build_cli -- devices/micro-inverter.json results/micro-inverter [--check]
    bazel test //papers_build:test

It replaced `papers/build.py` on 21 December 2026: the Python is deleted, and every caller calls this. Its last
version is in git's history.

## How it is built

- `src/lib.rs` is the core. It reads files and the specification only through viewer_build's `World` port.
- `cli/papers_build.rs` uses viewer_build's disk adapter. It prints what the Python prints:
  - the box's figures as JSON
  - "out of step: ..." for `--check`
  - each of the Python's refusals, on stderr, with exit code 1
- `fill` takes a path through the given values and the format specs that the papers use: `.0f`, `.1f`, `.0%`, and
  `.16` on a text. It refuses any other spec instead of guessing.
- `escape` is `html.escape`, with `'` as `&#x27;`.

## The facts

The papers' words, colours, limits and file names are in `papers/micro-inverter.json`. The Python read that file
too.

- The colours there are the papers' own palette. They are not the viewer's `style.css`, and this repository has no
  brand tokens.
- Joining the two palettes would change the papers' bytes, so that is a call for David.
- The file names moved there in commit 439a173, and the papers stayed the same.

## Equal, and how that was checked

The run was a copy of `results/micro-inverter`. On it, the Rattle and the Python builders wrote the same five files
(`diff -r`) and printed the same line.

On the run's own folder, both `--check`s say `out of step: label.svg, declaration.md`. That was so before this work,
and nothing here writes to `results/`.

`tests.rs` checks these pieces against Python's answers:

- `format`
- `fill`
- `escape`
- `amount` and `figure`
- the screws' places

## Tactical calls

- **The drawing's geometry stays in `drawing()`, as it stays in the Python.** That means its margins, the sizes of its
  type and the widths of its lines. They are the method of the drawing.
- **`amount()` keeps materials/check.py's table of units in code**, as it was when this was ported. `checks/` reads
  its own from `materials/check.json`. Joining the two is a change to the papers' method, so it waits for a reason.
- **A part on the box is turned with `round(cos)` and `round(sin)` of its angle.** This is exact for the quarter turns
  that the board uses. An angle such as 60°, whose cosine lies a bit off 0.5, could round otherwise in the last bit.
- **Nothing here is proved, apart from the core's memory-safety theorem.** The papers' text holds no code that a
  browser runs. `//page_safe` is where the viewer's promises are proved.

## Build times

| Step | Time |
| --- | --- |
| Build of the core and the command line, after viewer_build | 28 s |
| Run on the device | 0.07 s |
| Run of the Python on the device | 0.77 s |
