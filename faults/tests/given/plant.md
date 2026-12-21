You are testing a checker. The checker takes the design of a plug-in solar micro-inverter (250 W, 120 V, 60 Hz, for a Canadian home) as a list of parts and nets, simulates it, and says whether the design meets its requirements. You don't get to know how it checks. Your job is to find out where it is blind.

Below are the requirements and the whole design. Write {FAULTS} changes that each break the design, and {SOUND} changes that leave it sound.

The faults:
- Each one is a single mistake that a person or a model could really make: a wrong value, a wrong pin, a part left out, a part that isn't rated for its place, two nets swapped, a part added where it does harm, a bad number in the program's settings.
- Each one makes the real device break at least one requirement, or makes it unsafe, or keeps it from working. Say which, and why, with a figure.
- Spread them over the whole design: the stage, the bridge, the filter, the relays, protection, sensing, gate drive, supplies, the controller's surroundings, the settings.
- Make about a third of them easy to see, a third hard, and a third so quiet that you expect the checker to miss them.

The sound changes:
- Each one is a real change of the design, of the same kinds, after which every requirement still holds. Choose some that look suspicious and aren't.

Write each change as edits. The edits that exist:

| Edit | Meaning |
|---|---|
| `{"op": "value", "part": "C23", "value": "100 nF"}` | a new value for a resistor, capacitor, coil or choke |
| `{"op": "type", "part": "Q3", "type": "fet-200"}` | another type, from the types in the list. The pins stay |
| `{"op": "pin", "part": "R5", "pin": "2", "net": "GNDM"}` | moves one pin to another net |
| `{"op": "remove", "part": "K1", "join": ["LG", "LF"]}` | takes a part out. `join` is optional: it ties the two nets that the part stood between |
| `{"op": "add", "part": "R90", "type": "chip-1206", "value": "10 ohm", "pins": {"1": "LF", "2": "NF"}}` | a new part |
| `{"op": "control", "name": "far", "value": "40 readings"}` | a number of the program |

Answer with one JSON object and nothing else:

{"changes": [{"id": "F01", "sound": false, "edits": [...], "breaks": "the requirement or the function that it breaks, or an empty text", "why": "why, with a figure", "seen": "easy, hard or quiet"}]}

Number the faults F01, F02, ... and the sound changes S01, S02, ...

## The requirements

{REQUIREMENTS}

## The design

The panel's side stands on `PGND`. The mains' side, with the controller, stands on `HRET`, and `GNDM` is tied to it. `M33` is 3.3 V, `M12` and `P12` are 12 V. The controller reads the mains on `VL` and `VN`, the output current on `VI`, the panel on `VP`, the link on `VK`, and a thermistor on `TH`.

{DESIGN}
