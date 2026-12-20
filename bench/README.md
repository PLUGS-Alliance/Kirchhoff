# The Bench loop: a model designs an inverter, and the twin scores it

A model gets a brief and a catalogue of 69 real parts. It answers with a list of parts and the nets that they join. A program
builds the circuit, runs it through the twin's rooms, and gives a score. No person is in the loop, and the model has no tools.

```
python3 bench/score.py bench/reference.json OUT                     PLUGS's reference, which sets the index of 1
python3 bench/ask.py MODEL OUT --reference REF/score.json           one answer, scored
python3 bench/ask.py MODEL OUT --reference REF/score.json --rounds 3     the model sees its verdicts and tries again
python3 bench/rooms.py devices/micro-inverter.json OUT              the rooms alone, for a whole device file
```

It needs Docker with KiCad's image (ngspice runs in it, with no network), numpy, and `bazel build //twin`.

## How a design is scored

1. **Can it be built?** Names, pins, amounts, one circuit per phase, nothing that joins the panel's side to the mains' side.
2. **Is it complete?** `complete.py` has the functions that a device of this class needs. It looks for a part for each one, in the right place, with a fit rating. Some of them are musts: without a fuse or the relays, the score is 0, also when the simulation runs well.
3. **Hard limits.** Each room is a gate. One failed room makes the score 0.
4. **Figures of merit.** Energy lost (35 %), the least margin on a hard limit (20 %), the room under the greatest temperature (15 %), price (15 %), mass (15 %). Each one is a ratio to the reference, held between 1/3 and 3. The index is their weighted geometric mean.
5. **Score** = completeness x index. The weights are a placeholder, and PLUGS has to set them.

`progress` says how much of the list a failed design does meet. It is a diagnostic and not a score.

| Room | What it asks | How |
|---|---|---|
| stage | does the transformer empty in each period? | by hand formulas |
| ratings | steady currents and voltages beside each sheet | by hand formulas |
| loads | distortion, power, losses and peaks at 25 to 100 % | ngspice, each switching period |
| surge | 1, 2 and 6 kV between the blades | ngspice |
| closing | the rush when the contacts close, at six moments | ngspice |
| weld | does the link tell a welded contact from a sound one? | ngspice |
| sensing | does the chip read the mains while the relays are open? | ngspice |
| unplugged | the voltage between the blades 0.1 s after the plug is out, also with one relay welded | ngspice |
| noise | 150 kHz to 5 MHz beside the limits for homes | ngspice and a Fourier transform |
| trip | 5,104 islands, bad mains and healthy events | the twin's own rig, with the real control code |
| heat | each part at 50 degC and full load | an estimate, set by the twin's heat room on one board |

## What a score doesn't say

- The hand-in is the power circuit. The control board, the program and the layout are given.
- Heat is an estimate, for a hand-in has no board. Noise ends at 5 MHz, for the layout decides above that.
- There is no model of avalanche. A voltage past a rating means "past its rating", and not "destroyed".
- Nothing here was measured. `faults/` says how much the rooms catch of what another model planted.

## Files

| File | What it is |
|---|---|
| `brief.md` | what the model is told |
| `catalogue/parts.json` | 69 parts with 931 figures. 699 were read on a sheet, 194 are estimates and 38 are guesses |
| `family.py` | a hand-in to a device file, and the sums that follow from the parts |
| `complete.py` | the functions that a device needs, and steady ratings |
| `deck.py`, `solve.py`, `judge.py`, `rooms.py` | the circuit for ngspice, and its verdicts |
| `score.py`, `ask.py` | one score, and the loop with a model |
| `faults/` | faults that another model wrote, and how many the rooms caught |
