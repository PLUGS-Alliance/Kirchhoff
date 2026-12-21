# Opening and mending it

**Mains voltage inside, on the capacitors and on the four holes of J3 too.** Unplug it from the wall, then take the panel off, and wait five minutes. Measure C1 to C4 and the link before you touch anything.

## What the lamp says

| Lamp | Means |
|---|---|
| Slow, even blinks | It waits. After a cut that's five minutes |
| Lit, with short winks and a pause | It feeds the house. Each wink is a tenth of 250 W |
| 1, 2 or 3 flashes and a pause | A relay's contact has welded: the line's, the neutral's, or both. Change K1, K2 or both |
| 4 | A contact doesn't close |
| 5 | Too hot. It goes on by itself when it's cooler |
| 6 | The program is damaged. Swap the unit |
| 7 | The chip was never locked in the factory. Swap the unit |
| Dark | No sun, or F1 or F2 has melted |

## The way in

1. Undo 8 screws with a 3 mm key. They go back into the same threads.
2. Lift the lid. Its blocks let go of the parts, for nothing is glued.
3. Undo the four wires at J1 and J2.
4. Lift the board out. It lies on soft pads.
5. Unsolder the part from the back, one pin at a time.

## The parts that wear

| Part | What to buy | Why it goes | Joints | Steps in all |
|---|---|---|---|---|
| C1 | Nichicon UPW1J222MHD, 2200 uF | the electrolyte dries out | 2 | 6 |
| C2 | Nichicon UPW1J222MHD, 2200 uF | the electrolyte dries out | 2 | 6 |
| C3 | Nichicon UPW1J222MHD, 2200 uF | the electrolyte dries out | 2 | 6 |
| C4 | Nichicon UPW1J222MHD, 2200 uF | the electrolyte dries out | 2 | 6 |
| K1 | Omron G2RL-1A-E-CV, 16 A, 12 V coil, line, 12 V coil | the contacts weld or burn | 4 | 8 |
| K2 | Omron G2RL-1A-E-CV, 16 A, 12 V coil, neutral, 12 V coil | the contacts weld or burn | 4 | 8 |
| RV1 | Littelfuse V14P150P, with a phenolic coat, 150 VAC | each surge takes a little of it | 2 | 6 |
| RV2 | Littelfuse V14P150P, with a phenolic coat, 150 VAC | each surge takes a little of it | 2 | 6 |
| F1 | Littelfuse 021506.3MXP, 6.3 A time-lag, 6.3 A | it melts once | 2 | 6 |

A soldering iron, solder wick, a 3 mm key, a small screwdriver and a meter are enough. Each part is a catalogue part, and none is paired with the program.

## Closing it

Lay the ring of foam back in the rim, and turn each screw until the lid touches. Then measure from the plug's earth pin to the box: 100 mohm at most. If it's more, don't plug it in.
