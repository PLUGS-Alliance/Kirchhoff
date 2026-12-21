# The viewer

One HTML file that shows what was built: the board layer by layer, its schematic, what each station said of it, the scores, what it's made of, and the board in 3D. It works on a phone and asks the network for nothing.

```sh
FLAGS="--disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
bazel run $FLAGS //viewer_build:viewer_build_cli -- devices/micro-inverter.json results/micro-inverter micro-inverter.html
bazel run $FLAGS //viewer_build:viewer_build_cli -- --check devices/micro-inverter.json results/micro-inverter micro-inverter.html
bazel test $FLAGS //viewer_build:live_test
```

The builder is `viewer_build/`, in Rattle. It replaced `build.py`, `model.py`, `sheet.py` and `symbols.py` on 21 December 2026, and writes the page they wrote, byte for byte. The files here are the page and the facts it reads.

## How it stays in step

The page holds no figure of its own. The builder reads the device file, `board.jsonl`, `verdicts.txt` and the JSON files beside it, and writes the page from them. The same inputs give the same bytes. The page says at the foot of Stations which files it was made from, with a short sum of them and their commit. The sum holds the page's own files and the builder's sources too, the files that `viewer.json` names in `own`. `--check` makes the page again and exits with 1 if the file is another one, so a run can end with it.

Scores and Materials come from `scorecard.json` (`//classspec:scorecard`) and `materials.json` (`//checks:materials`) in the results folder. Without them the page has no such tab.

A station that isn't in `verdicts.txt` can write `findings.json` into the results folder, in the form of `fixtures/findings.json`. The page shows it as it shows the rest. The figures in `fixtures/` are made up.

When the device file is newer than the board, the page names the parts that are not on the board and those that have changed. The schematic shows every part at all times.

## Its files

| File | What it does |
| --- | --- |
| `viewer.json` | Every word, figure, pattern and file name that the builder writes, and `own`: the files the stamp sums as the viewer's own |
| `sheets/` | Hints for a device's schematic: blocks, places, and a sentence for each. A part with no hint gets a place near what it joins, and a device with no hints still gets a schematic |
| `page.html`, `style.css`, `app.js`, `solid.js`, `scores.js` | The page. `solid.js` is the 3D view, on plain WebGL, and `scores.js` the scores |
| `font.woff2` | Atkinson Hyperlegible Next, cut down to the letters that the page uses. Its licence is `font-OFL.txt` |
| `look.mjs` | Goes through the page in a browser, by touch and by mouse, and takes pictures. It needs Playwright |
| `fixtures/findings.json` | Made-up findings of three stations, for the checks |

In `viewer_build/`, `src/` works out one model from the inputs (parts, nets, copper, stations, figures) and draws the schematic, and `cli/viewer_check.rs` checks the page without a browser: it follows every wire of the schematic back to the device file, lays the board beside the Gerber and drill files, reads the page's colours at 4.5 to 1 in both themes, and makes the page again from changed inputs. `//viewer_build:live_test` runs it on the files in the tree.

## Hints for a schematic

`sheets/<device>.json` is optional. A block's `parts` gives each part a place as `[x, y]` on a grid, then its turn in degrees, `"mirror"`, and the side of its words: `"r"`, `"l"`, `"a"` (above) or `"b"` (below). For a chip, `left` and `right` list its pins from the top. `ports` gives a net's name a place and the side that it points to, `via` gives points that a net's wire has to pass, `wire` and `flag` draw a net as wires or as names in this block only. Text in braces, such as `{rating.frequency}`, is filled in from the device file, and a sentence that names a part which is gone is left out.

## What it leaves out

- The solids in 3D have each case's own length, width and height. Their shapes are drawn by the kind of part, not from a maker's model.
- A share of a limit is the figure over its limit, or the limit over the figure where the limit is a least. It isn't a chance of failure.
- The heat layer colours a part by its own ceiling. The temperatures across the board are in `heat.svg`.
- The page can't change the design.
