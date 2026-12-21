# The viewer

One HTML file that shows what was built: the board layer by layer, its schematic, what each station said of it, the scores, what it's made of, and the board in 3D. It works on a phone and asks the network for nothing.

```
python3 viewer/build.py devices/micro-inverter.json results/micro-inverter micro-inverter.html
python3 viewer/build.py --check devices/micro-inverter.json results/micro-inverter micro-inverter.html
```

It needs Python 3 and nothing else.

## How it stays in step

The page holds no figure of its own. `build.py` reads the device file, `board.jsonl`, `verdicts.txt` and the JSON files beside it, and writes the page from them. The same inputs give the same bytes. The page says at the foot of Stations which files it was made from, with a short sum of them and their commit. `--check` makes the page again and exits with 1 if the file is another one, so a run can end with it.

Scores and Materials come from `scorecard.json` (`bench/scorecard.py`) and `materials.json` (`materials/check.py`) in the results folder. Without them the page has no such tab.

A station that isn't in `verdicts.txt` can write `findings.json` into the results folder, in the form of `fixtures/findings.json`. The page shows it as it shows the rest. The figures in `fixtures/` are made up.

When the device file is newer than the board, the page names the parts that are not on the board and those that have changed. The schematic shows every part at all times.

## Its files

| File | What it does |
| --- | --- |
| `model.py` | Reads the inputs and works out one model: parts, nets, copper, stations, figures |
| `sheet.py`, `symbols.py` | Draw the schematic: symbols, places, wires, names of nets |
| `sheets/` | Hints for a device's schematic: blocks, places, and a sentence for each. A part with no hint gets a place near what it joins, and a device with no hints still gets a schematic |
| `page.html`, `style.css`, `app.js`, `solid.js`, `scores.js` | The page. `solid.js` is the 3D view, on plain WebGL, and `scores.js` the scores |
| `font.woff2` | Atkinson Hyperlegible Next, cut down to the letters that the page uses. Its licence is `font-OFL.txt` |
| `test.py` | Checks without a browser. It follows every wire of the schematic back to the device file, and lays the board beside the Gerber and drill files |
| `look.mjs` | Goes through the page in a browser, by touch and by mouse, and takes pictures. It needs Playwright |

## Hints for a schematic

`sheets/<device>.json` is optional. A block's `parts` gives each part a place as `[x, y]` on a grid, then its turn in degrees, `"mirror"`, and the side of its words: `"r"`, `"l"`, `"a"` (above) or `"b"` (below). For a chip, `left` and `right` list its pins from the top. `ports` gives a net's name a place and the side that it points to, `via` gives points that a net's wire has to pass, `wire` and `flag` draw a net as wires or as names in this block only. Text in braces, such as `{rating.frequency}`, is filled in from the device file, and a sentence that names a part which is gone is left out.

## What it leaves out

- The solids in 3D have each case's own length, width and height. Their shapes are drawn by the kind of part, not from a maker's model.
- A share of a limit is the figure over its limit, or the limit over the figure where the limit is a least. It isn't a chance of failure.
- The heat layer colours a part by its own ceiling. The temperatures across the board are in `heat.svg`.
- The page can't change the design.
