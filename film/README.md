# film: one viewer from a part to the feeder

One picture that goes from one part, through its board, its program, its box and its wall, to a house over a year and a feeder of 1,024 homes. The viewer plays it on a screen or a phone. One command draws it as a film of 89 seconds.

**Every figure and every light that changes comes from a saved run of a model. Nothing here has been built or measured.** What is drawn by hand or made up is in the table below, and the film says so on the screen.

```bash
bazel build //film
film/make.sh rough     # 1280 x 720, about 3 minutes on the laptop's NVIDIA card
film/make.sh final     # 1920 x 1080, about 15 minutes
```

`film/record.sh` makes the saved runs again. `out/film/index.html` is the viewer: serve the folder and open it. `#level=firmware` opens one level alone, and `#t=31.5` opens at a second.

`stills/` holds one picture of each shot.

## The seven levels

| Level | What moves | Where it comes from | What is drawn or made up |
|---|---|---|---|
| Component | Nothing but the camera | The shape is KiCad's model of the part; the maker and the order number are the device file's | The marking on top, and the materials |
| Board | 1,518 pieces of copper and 131 parts go on in turn | The order in the log of the program that searched for the board, `results/micro-inverter/board.jsonl` | How a part flies in, and the time between two of them |
| Firmware | The lamp, seven pins, the tracks they drive, the current | `runs/wait-pins.csv`, `first-pins.csv`, `full-pins.csv`, `full-wave.csv`: the program's own bytes on the chip's model in the rig | How fast a signal crosses the board, and the glow |
| Enclosure | Nothing measured | The product designer's shapes | How it goes together |
| Wall | The lamp, the watts, the relays' moment | `runs/wait-pins.csv`, `start-pins.csv`, `start-power.csv` | The wall, the outlet, the cord, the panel, the beads of light |
| Home | 365 days: what the house draws, what the device sends, the weather, the sun's place | `runs/home-year.csv`, the case that passes against GridLAB-D | The house's looks. Solar bars are drawn 10 times as tall. Snow lies where the week's mean is under zero. The house's own figures are PLUGS's guess at a new house in Calgary |
| Feeder | 1,024 homes join between 9:00 and 12:00; the load on each stretch of wire | `runs/street-day.json`, on the feeder of `scale/` | The homes, their loads and the day are made up. When each joins is dice. The streets stand closer than the wires are long, and are drawn dark so that the lights show |

The file that a level is played from stands at the top left. The clock at the top right says how fast a run is shown: real time, slowed, or sped up.

## Who made what

The firmware has the longest shot. The film says that an AI model wrote the program, as the licence note in the root `README.md` does. A search placed the parts and the copper, and the proved crate `board/` accepted them. The film says what still fails.

## The cuts

`cuts/` holds two films and a clip made from the same shots, each in one JSON file: which seconds of which level, how fast, and the words with their times. `viewer/cut.js` draws them.

```bash
film/cuts/make.sh kirchhoff    # Kirchhoff in 2:16, for YouTube and X
film/cuts/make.sh plugs        # PLUGS in 0:44
film/cuts/make.sh clip         # 0:35, tall, for a phone's feed
film/cuts/make.sh covers       # the two cover stills
```

Add `rough` for a quick one. Each writes the film, a smaller one for a page, the captions as `.srt` and a voice script. `cuts/words.py` stops the work if a film is too long for X, if a caption leaves too fast to be read (over 17 characters a second), or if a figure in it isn't what `cuts/canada.json` gives.

The province and country shots are **published figures and not a Kirchhoff run**: Statistics Canada, table 25-10-0021-01, 2025, preliminary. A circle's area is the electricity made, and the circle inside it what was sent to other provinces. The table gives no pairs, so no flow is drawn from one province to another. The lines join neighbours that trade power, and their length and place are drawn. The device's drawing, the bytes that scroll by and the loop are drawn too. The bytes are the program's own.

## The scene

`film scene` (Rattle, `src/scene.rs`) reads the device's file, its board log, the product designer's labels, the schematic's sheets, the house and the street's run, and writes `scene.json` in one format, `kirchhoff-scene/1`. The viewer reads that file and knows no device. Words in braces in `film.json`, such as `{count.parts}`, are filled from the same files.

| Key | What it holds |
|---|---|
| `hero`, `lamp`, `columns` | The part to start on, the light, and the names of the pin log's columns |
| `levels` | For each level: its seconds, its words, its camera, and which second of which run it plays |
| `parts`, `blocks` | Each part's maker, order number, pins and nets; the schematic's blocks and what each does |
| `board` | Size, nets, footprints, places, and the copper in the order it was laid |
| `box`, `things`, `house`, `sky` | The box's heights and pieces, the house's size, and where the sun is seen from |

A device with no 3D picture still loads: its parts are drawn as blocks from their footprints. `second/` is one, a made plug-in meter of 11 parts, and no figure in it is real.

## Checks

`node film/checks.mjs` loads both devices and draws every level alone. At some 360 moments it reads the lamp's brightness from the viewer and compares it with the same mean worked out apart, from the CSV. It adds up the year's hours, and counts the homes that have joined. `film/perf.mjs` measures frames on a phone's screen. On 21 December 2026, on a Galaxy A55's screen as Chrome emulates it, with the main thread slowed 4 times and the laptop's integrated graphics: 60 frames a second for the first five levels, 30 for the feeder, and 30 to 60 for the home, by how busy the laptop was. No real phone has been tried.

## What it rests on

- `scale/` is copied from the branch `simulation-at-scale`, commit 815df6d, with one name changed: the heat pump's `wait` is `rest`, so that `//once` does not take it for the mains' wait.
- The film's runs were made on 21 December 2026 with the mended program of 13,192 bytes, the one that `results/micro-inverter/release.json` records. The first film of 89 seconds was drawn from runs of the program before it, 13,176 bytes, which failed one gate.
- `runs/start-pins.csv` leaves out the bridge's four switches, whose beat over five minutes would be 36,000 rows. `runs/full-pins.csv` has them for a quarter of a second.
- The last words say that the design passes 41 of 41 test runs and that one extra test still fails. The 41 are the last full run's. The extra one is `jump-quick` on the chip's model under Hydro-Québec, 2 of 216 healthy steps cut off (see the root `README.md`).
- On the street, the made solar, the batteries and the made inverter's voltage response of `scale/` are taken out. Only the device's own power and its own high-voltage trip are left. It did not trip.
