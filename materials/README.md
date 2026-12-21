# The materials check

It weighs what the device is made of, from its device file and its routed board, and says which metals are on a list of critical minerals, where each could go at the end, and what a recycler could be paid.

```sh
FLAGS="--disk_cache=$HOME/.cache/kirchhoff-disk-cache --jobs=4 --local_resources=cpu=4"
bazel run $FLAGS //checks:materials -- devices/micro-inverter.json results/micro-inverter --before results/micro-inverter/materials-filled.json --out results/micro-inverter/materials.json
bazel run $FLAGS //checks:add -- 1000=results/micro-inverter/materials.json        # a feeder with 1,000 of them
bazel test $FLAGS //checks:live_test
```

The check is in `checks/`, in Rattle. It replaced `check.py`, `add.py` and `test.py` on 21 December 2026, and writes the files they wrote, byte for byte. The files here are its facts (`check.json`), its parts (`parts.json`) and its prices (`market.json`). `--before` reads an earlier run, here the box filled with silicone, and adds a line on how the two differ. The kept `results/micro-inverter/materials.json` is what the first line writes.

It is no gate. The class names no least share that has to come back, so there is nothing to pass or fail.

## Where the grams come from

| What | From | Mark |
|---|---|---|
| Copper on the board | The routed board, drawn on a grid of 0.1 mm, so that copper on copper counts once. Another count of the same shapes gave 46.4 and 13.3 cm², and this one 46.0 and 13.0 | K |
| Laminate, plating, solder | The board's size, its holes and its pads | E, and ? for the pins' solder |
| The box, its blocks and pads | The same figures that the heat station uses | E, and ? for the pads' density |
| Each part | `parts.json`: one entry for each of 38 kinds | K for 1, E for 6, ? for 31 |

K is read in a maker's document, E is worked out from one, and ? is a guess. Their errors are added as if all were wrong the same way: 3 %, 20 % and 50 %.

## What came out on 20 December 2026

| | Box filled with silicone | Box that opens |
|---|---|---|
| Mass | 3.2 kg | 1.6 kg |
| Share with a place to go | 28 % | 96 % |
| Scrap today, Canadian dollars | 3.06 | 4.27 |
| Metals at market price | 7.85 | 8.53 |
| The board at its hottest, of 130 °C | 115.2 | 104.4 |

In the box that opens: 1.08 kg of aluminium, 88 g of copper (53 to 124), 30 g of manganese, 2.5 g of tin, 0.5 g of silver, 6 mg of gold. 18 of the metals are on Canada's list of 34 critical minerals. Aluminium is nearly all of their mass.

## What it doesn't say

- A place to go isn't the same as recovered. From the board, a smelter gets the copper, silver, gold and tin, and burns the rest.
- Nobody publishes how long it takes to open such a box, and that decides whether it pays. The scrap prices have no work in them.
- A list can mean a purer grade than what is in here. The European one names manganese and nickel for batteries, and titanium and silicon as metals.
- Only one maker has a full declaration that we could open, for the 600 V switch. Others ask for a sign-in, or give none.
- No plug, cord, screw, label or packaging is in the device file, so none is weighed.
- `market.json` has each price with its day and its page. Circuit-board scrap is priced as of April 2026. Prices of manganese, cobalt, bismuth, antimony, gallium and silicon are from China.
