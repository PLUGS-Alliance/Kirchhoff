# classes: what belongs to one class of device

`classes/CLASS.json` is one saved file for each class of device. It names the class's own device, its stations, its fact
files (kinds, functions, board, circuit, family, pins, catalogue, weights, merits, scorecard, compare, brief, faults and
papers), its worlds and places, its pools, and the folders of its kept results. The crate `//classes` reads it.

A program takes a design. The design names its class (`"class": "micro-inverter"`), and the class file names every other
path. A design that names no class is of the class that `requirements/specification.json` pins. So no program names a
class, and none falls back on another class's file.

| Key | What it holds |
|---|---|
| `device` | The class's own device: what a program takes when it is given none. |
| `rig` | What the twin models round a device of the class: `flyback-bridge` (a panel, two flyback stages, a link, a bridge, a filter and a relay in each line) or `switched-load` (the mains, a fuse, a relay and an outlet, with no power stage). |
| `program` | The control program that the class's devices run. `build`: the file that says how it is built (`firmware/build.json`). `chip`: the part that is its chip. `drives` and `reads`: the nets at the chip's pins that no other file names, by what the program does with them (the stop, the lamp, the panel's reading). The composer adds the rest from `files.board` and `files.family`. The twin finds the pin in the design, so a board may use other pins. |
| `stations` | `list`, the file that says what each station is; `device`, the stations of a whole device; `hand-in`, those of a hand-in. |
| `files` | One path for each kind of fact. `family` is for a class with a builder of hand-ins, and holds the names of its nets and pins too. A class with no builder gives those names in `roles`. |
| `worlds`, `places` | The facts of stages 1 to 5 and of stages 6 to 10, by the stage's name. |
| `pools` | The labelled cases of stages 2 to 10, by the stage's name. |
| `pool` | The folders whose files the stamp counts as the pool. |
| `results` | `device`, the device's own full run; `bench`, the hand-ins; `faults`, the fault runs; `stages`, the ten stages. |

A class may lack any key. A program that needs it stops, and says so in the same words everywhere: "the smart-plug class
has no files.family (classes/smart-plug.json)".

The class's limits, pin and requirement rows are not in the file. The Specification port finds them by the class's name:
`requirements/limits/CLASS.json`, `requirements/specification.json` or `requirements/specifications/CLASS.json`, and
`requirements/CLASS.json`.

## To add a class

1. Pin its specification and write its limits and rows (DATA-MODEL.md, "Choosing the class").
2. Write `classes/CLASS.json` with the keys that the class has. Leave out what it has not.
3. Put `"class": "CLASS"` in each device file of the class.
4. Put the class's own worlds, places, pools and list of stations in a folder of the class, such as `worlds/CLASS/` or
   `bench/CLASS/`, and name them here.
5. Run `bazel run //once`: a fact that each class has of its own may stand in each class's file, and nowhere else.

## Tactical calls, and why

1. **The file is called a class file, not a profile.** The specification already calls a utility's settings a profile
   (`bc-hydro`, `hydro-quebec`). Two meanings of one word in one stamp would be read wrongly.
2. **The files stay where they are.** The class file points at `bench/family.json` and the others. To move them would
   change every link and every kept stamp, and give nothing that a path does not.
3. **`engine/engine.json` keeps what is the same for every class**: how each adapter runs, the score's arithmetic, the
   graders in code and the proofs. What it had of the inverter's moved here.
4. **The stamp names the class file and the graders that it names** (`stamp.class_graders` in `engine/engine.json`), not
   every class's. So a change to a smart plug's world does not age the micro-inverter's stamp.
5. **A missing key is a refusal, not a default.** A default would be the inverter's file, which is how a plug came to be
   judged as an inverter.
6. **`--results` for a device that is not its class's own.** The stages read the device's kept run. Without the flag, a
   second inverter would be judged on the first one's figures.
7. **The reader is checked, and reads the disk itself.** The engine reads the same file through its Store port, so that
   the stamp names it by hash.
8. **The composer writes the rig into the device file** (`Spec::compose`), as it writes the limits, for the twin reads one
   file and no other. A design whose power path isn't its class's names its own `rig`, and the composer leaves that alone.
9. **The twin refuses a rig that it hasn't, by its name, and a device that names none.** There is no default, for the
   default would be the inverter's. The key is new and optional here, so a class file without it still reads; the stations
   that need a rig say what is missing.
10. **`files.roles` is apart from `files.family`.** The engine takes a `family` to mean that the class has hand-ins to
   build. A plug has none, and the gates still have to know which net is its outlet.
11. **The class names nets for the program, not pins.** The pin is where the net ends at the chip in the design, so the two
   can't disagree, and a second board of the class may put its lamp elsewhere. What stands behind a pin that reads is found
   from the net too: its resistors, each followed through the nets that the design calls divided, and its capacitors.
12. **The composer writes the program into the device file** as it writes the rig (`spec/core/src/program.rs`), and both keys
   are optional. It takes the orders of the switches, the bridge and the relays, and most readings, from the files that the
   gates read, for they stood there already: `//once` refused a second copy in the class file. A class
   without one is refused where a program is needed: "the smart-plug class has no program.build".
13. **A family of hand-ins names its rig too** (`rig` in `files.family`). Its builder knows the flyback and the bridge alone,
   and refuses a family, or a hand-in, that is for another rig.
14. **A smart plug has its own list of stations** (`bench/smart-plug/stations.json`). The words of a station name its
   laboratory rig, and the micro-inverter's say 50 °C and two contacts.
