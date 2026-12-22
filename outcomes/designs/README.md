# Designs that test the audit

Each file is one change to a design that passes everything (`base.json`, Opus's third hand-in; or the reference control board, `devices/micro-inverter.json`). The two boards are whole copies of the reference device with one change, so they are in `given/`. Run on 22 December 2026.

The last column is what **version 1** of the Bench said. Four of the seven verdicts were wrong: three sound designs were failed or marked down, and one unsafe design passed. What version 2 says is in [`../VERSION-2.md`](../VERSION-2.md).

| Design | What is unusual, or tidy | What a person would find | What version 1 said |
|---|---|---|---|
| `six-high-bleeders` | six resistors of 270 kohm in parallel, where two of 56 kohm are usual | Sound, with little to spare: 33 V or less on the blades from 0.1 s on with a relay welded (the limit is 34 V), and 5 V with one of the six open | **Marked down wrongly.** "Nothing empties its capacitors": completeness 95 % |
| `board-snubbers` | 68 ohm and 10 uF at each relay's coil, no diode | Sound: the coil's energy goes into the capacitor, and the transistor sees 26 V of its 50 V | **Failed wrongly**, by rule 4: "diodes beside its coil: 0" |
| `board-own-supplies` | each high driver has its own isolated 12 V supply, with 1 uF | Sound: the supply holds the driver for as long as it runs | **Failed wrongly**, by rule 3: it "loses 12.5 V in a half-cycle", as if the 1 uF were all it had |
| `one-bleeder` | tidy: one capacitor and one resistor at the plug | Unsafe with one part open: 200 V on the blades | **Passed wrongly.** Completeness 100 %, and it passes the five stations that were run. With the resistor open only `broken` asks, and hand-ins don't get that station |
| `no-choke` | no common-mode choke | Not sound: 41 dB over the noise limit | Failed, rightly, by the noise station. The list of parts adds nothing |
| `no-noise-return` | no capacitor across the insulation | Not sound: 38 dB over | Failed, rightly, by the noise station |
| `no-coil` | no coil between the bridge and the mains | Not sound: 8 dB over | Failed, rightly, by the noise station |

We hoped that one of the last three would be sound without its part. None was. They show the other half of the point: where the outcome is measured, a design that needs the part fails without any rule that names it.

## What was run

For version 1 the seven weren't given a full score. Each hand-in got its completeness, and then noise, unplugged, surge, closing and weld, which are the stations that a change to the filter or the bleeder can move. `loads` takes eight minutes for each design here and was run on `base.json` only, which passed. The two boards got the control board's rules.

    bazel run //engine:score -- outcomes/designs/one-bleeder.json OUT       # writes OUT/device.json first
    bazel run //circuit_stations/cli:stations -- OUT/device.json OUT/st --only noise,unplugged,surge,closing,weld
    bazel run //gates/cli:gates_cli -- small outcomes/designs/given/board-snubbers.device.json

For "one part open", take the resistor out of `OUT/device.json` and run `unplugged` again.

The snubber's peak, worked out: at most 12 V + 68 ohm x I + I x the root of L / C, with I = 12 V / 360 ohm. That is 26 V with the device file's 1.2 H, which is a guess (?), and 29 V with 2 H. The transistor stands 50 V (BSS138). Version 2's rule 4 works out the same and says 27.1 V, with 12.6 V as the most that the supply gives.

The file first gave the two resistors a `value` and no `ohms`. A rule reads `ohms`, and leaves out a resistor that doesn't state it. Corrected on 22 December 2026.
