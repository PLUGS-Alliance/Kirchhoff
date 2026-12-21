# The product designer

David, 20 December 2026, on the full product designer: see the whole device, tilt it, open it, see the boards and wiring, and make it "part of the simulation... part of the tests... part of the image", "detailed enough that could be sent and produce a real working device that matches the specification".

This file covers the first working slice, built on 20 December 2026 on the branch `product-designer`, and the plan from here. `BUILD.md` lists what a fabricator and an assembler need, and what is still missing.

## What it makes today

From the micro-inverter's device file, the board room's log and one new product file, two commands make the following.

| Output | What it is |
| --- | --- |
| `board3d.kicad_pcb` | The released board for KiCad. The stack is 1.0 mm, as the design says, not KiCad's default 1.6 mm. 115 of the 131 parts carry KiCad's own 3D model, each turned and offset onto the land the board room drew. Six mounting holes are added. |
| `board.glb` | KiCad's 3D picture of that board (11 MB). It is made again by `make.sh` and is not committed. |
| `product.glb` | The rest of the device, as solids from the product file (1.5 MB). It holds the machined box and lid, the gasket, the lid's eight screws and the nuts in the rim, the blocks and gap pads that cool the board, and the liner. It also holds the bosses and nylon screws that hold the board down, and the lid's pedestals. It adds two MC4 inputs, a cord grip, an earth stud and a light pipe, and the 16 parts that KiCad has no model for, drawn from their datasheets. It ends with the six wires inside. |
| `bom.csv` | 55 lines covering all 131 parts. Each line gives the maker's order number with its mark: 57 orders known (K), 16 estimated (E) and 12 guessed (?) across the catalogue. The two transformers are listed as made to order, from their TDK core and former. |
| `mechanical.csv` | 24 lines: the box, the screws, the sheets, what goes through the walls, each wire with its cut length, and the ferrules, lugs and label. |
| `findings-fit.json` | Whether the device fits together. |
| `findings-insulation.json` | How far every piece of bare metal stands from the earthed box. |
| `findings-picture.json` | How KiCad's models compare with the datasheets. |
| `labels.json` | What each part is and what to order, for the viewer. |
| `viewer/` | The phone viewer: tilt, open, X-ray, cut away, tap a part to see its order number and what the checks found on it. `make.sh` copies it and its files here; it is not committed. |
| `shots/` | Eight pictures for posting, 3200 by 2000 pixels: closed, open, inside, X-ray, cut away, from above, the wire entries and the clearances that fail. |

Run it from the repository's root, after the twin's board room:

```
product/make.sh products/micro-inverter.json results/micro-inverter
node product/viewer/shots.mjs results/micro-inverter/product/viewer results/micro-inverter/product/shots
```

The second line draws the pictures for posting, at twice the pixels, with no controls on them.

## Where the facts live

The data model in `DATA-MODEL.md` holds here: code holds methods, files hold facts. The crate `product/` holds no part, no place and no limit.

| File | What it holds |
| --- | --- |
| `products/micro-inverter.json` | A new entity, the **product**: how the box is made, where each screw goes, the pads, the liner, the leads, the mounts, what comes through each wall and the lid, each wire's route, and the loose hardware. Every figure is `[amount, mark, source]`. It names the device file, the catalogue and its own limits. |
| `catalogue/parts/<type>.json` | One file for each part type: 39 on the board, 19 off it. Each has its orders by value (maker, number, mark, source, the date it was read, alternates), its body (the datasheet's dimensions, its height as a figure, and either KiCad's footprint and model or a shape drawn from the datasheet), its mass and notes. This is where `DATA-MODEL.md` puts part types. |
| `catalogue/kicad/` | The 22 KiCad footprints that the models are matched against, with their licence. |
| `requirements/limits/micro-inverter-product.json` | The product's own limits: how far a model may lie off its land, how far a land's height may be off the datasheet's, room under the lid, interference, the fewest mounts, and the thickness of insulation that may stand alone. It is a separate file, so that the Bench's pinned limits file is not changed. |

The device file's `box` and `case` sections still say what the box must be, and the heat room reads them. The product file says how the box is made. When `DATA-MODEL.md` sorts the device file, `box` and `case` should move into the product file. That change goes through the Ops task "Architecture and data model".

## The frame

Every place is in millimetres, measured from the board's corner where its files have x and y at 0:
- x runs along the board.
- y runs down the page, as the board's files draw it.
- "up" runs from the inside face of the box's floor.

The glTF files use metres, with up as y, so `board.glb` sits on `product.glb` after one lift of `box.below`.

## The checks

**Fit** (`findings-fit.json`):
- For each KiCad model, it finds the quarter turn and offset that put KiCad's pads on the land's pads. It scores the worst pad, and that worst pad must be within `fit.model_off`.
- The land's height, which the heat room and the lid use, must be at least the datasheet's. For a part that the lid cools through a pad, it must also be within `fit.height_off`.
- No two solids may go into each other, except a wire into what it is joined to.
- It finds the room between the lid and every part without a pad.
- It checks the gap pad's thickness against the gap it fills.
- It checks the light pipe's gap to its lamp.
- In front of every terminal's wire entry, it needs straight room for the ferrule and three of the wire's diameters to bend.
- It counts the mounts.
- It checks the wall's thickness against what each panel input takes, and the inputs' spacing.

**Insulation** (`findings-insulation.json`): for every piece of bare metal (pads, leads below the board, solder fillets, tracks, vias, plates, the bulk capacitors' cans), it takes the nearest earthed metal (walls, lid, blocks, pedestals, bosses, the earth stud, bare floor). The limit is `board::distance(kind, Earth)`, the board's own proved rule. It is 3 mm for the mains side and 6 mm for the panel side and the switching nodes. The air path is the shortest of three:

- straight through air;
- round the board's nearest edge, when the two are on opposite faces of the board, which is solid between them;
- round a sheet's edge, when a gap pad or the liner lies between them and reaches past one of them on every side. Then the path is at least the sheet's thickness plus √(g² + v²). Here g is how far the sheet reaches past the metal, and v is how far the metal stands off the sheet.

A lead that comes through the board gets no credit from a sheet, because the sheet has a hole for it.

The rule of the shortest path through air is the definition of clearance in IEC 60664-1, as it is commonly quoted; this check measures it with boxes and rods, not with the true surfaces. Rods are measured disc by disc every 0.25 mm. Every distance is in millimetres to 0.01. Creepage along surfaces is not yet measured; see "Not done".

**Picture** (`findings-picture.json`): KiCad's model height against the datasheet's. It judges only the picture, so its verdict does not set the exit code.

**Mounts:** the board's files have no holes, so the designer finds places for them. It searches a 0.5 mm grid outward from six anchors at the corners and the middles of the long sides, and takes the nearest place that holds every rule:
- The hole must be `hole/2 + board::edge(kind)` from all copper.
- The earthed boss under it must be `board::distance(kind, Earth)` from back copper, and from front copper through the board's thickness.
- The screw's head must keep `mounts.keep` from every part's body.
- The boss must keep `mounts.keep` from every block.
- Holes must be at least 20 mm apart.

It found all six: (4, 4), (231, 4), (4, 126), (231, 126), (117.5, 4), (146.5, 126).

## What it found on 20 December 2026

Fit holds 75 of 83 findings. Insulation holds 186 of 211. Each failure is real: none comes from a fault of the model that we know of.

| Finding | Parts | Value against limit | What would fix it |
| --- | --- | --- | --- |
| Blocks under the board stand too close to leads that come through it | 22 parts, among them T1, T2, R1, R2, L3, L4, F1, J2, K1, K2 | 2.5–3.3 mm against 3 mm (mains) and 6 mm (panel side) | The heat room keeps a block `box.blocks.clear` = 2.5 mm from every pin. It should keep `board::distance(kind, Earth)` plus the lead's half width, by the pin's kind. That is the heat room's change to make. |
| The lid's pedestals over R1 and R2 pass beside bare capacitor cans | C1, C2 | 1.8 and 2.4 mm against 6 mm | Trim the two pedestals 6 mm back from the cans, or order capacitors with an insulated top. |
| The panel input's copper is too near the left wall | J1, net PV | 5.66 against 6 mm | Widen `box.side` from 4 to 4.5 mm, or move J1 0.5 mm inward. |
| No room for the wire to go into the terminals | J1, J2 | 8.5 and 2.75 mm against 23.3 and 23.9 mm | J2's entry faces the wall 4.5 mm away; C3 stands 8.5 mm in front of J1's. Turn J2 to face inward, and move C3 or turn J1. The entry side is marked ? until each maker's drawing is read. |
| The light pipe ends 4.2 mm above the LED | D8 | 4.2 against 1 mm | A 44 mm pipe. Bivar's standard lengths are to be checked. |
| Land heights lower than the datasheet's | fuse, diode-fast | 5.3 against 6.35 mm, 2.3 against 2.5 mm | Raise the lands' heights in the device file. |
| A lid-cooled land 10.1 % off the datasheet | diode-sic | 10.09 against 10 % | Set the land to 2.18 mm. |
| KiCad's 2512 footprint is 0.55 mm off the land | R22 | 0.55 against 0.5 mm | Look at the land; the shunt's own pads may differ from KiCad's. |

The picture is off for 14 types, among them J1's KiCad model, which is of the taller MKDS 3 (18 mm against 9.5 mm). The checks use the datasheets, so this changes only the renders.

## Tactical calls

Each was made here, on 20 December 2026, and is written in the product file with its mark.

| Call | Why |
| --- | --- |
| The box is machined from 6061-T6, black-anodised, with 6 mm corners and a flat 3 mm lid. | The heat room cools the board through blocks that come up from the floor and down from the lid. Only a machined box gives those blocks, and 6061 is the common alloy for it. Anodising is masked where earth has to conduct. |
| Eight M4 screws go into clinch nuts (PEM CLS-M4-1) pressed into the flange. | Research found that a tapped M4 in a 3 mm rim engages only 0.75 of its diameter. A clinch nut holds in 6061-T6, and the FHS/CLS series is the one that holds in a material this hard. |
| The gasket is HT-800 silicone foam, 1.6 mm, squeezed to 1 mm on a hard stop. | That is a stock thickness. The hard stop sets the squeeze. |
| The gap pads reach 6 mm past their blocks and pedestals. | 6 mm is the most that the board's rule asks of any net to earth, so air round a pad's edge is never shorter than the rule. Each pad has a hole for each lead. |
| A Formex GK-17 liner (0.43 mm) lies on the floor, cut to the blocks. | The leads stand 1.5 mm below the board and the floor is earthed. The liner covers the floor except at the blocks. |
| Bosses of Ø7 mm, tapped M3, are machined up from the floor, with nylon screws. | A nylon screw adds no earthed metal at the board's face. |
| Both MC4 inputs go on the top wall at 20 and 45 mm, 25 mm apart; the cord grip goes on the right wall at 104 mm and the earth stud at 124 mm. | These are the stretches of wall with no tall part in front of them, and 25 mm is the maker's spacing. |
| The wires run in the 4 mm side gaps and above the tall parts. | That is the only free room. Their routes are in the product file, point by point. |
| A bond wire runs from the lid to the earth stud. | The lid is earthed through a wire, not through its anodised screws. |
| A light pipe goes over D8. | The status LED can be seen with the box closed. |
| 16 parts are drawn from their datasheets as boxes and cylinders. | KiCad has no model for them, or its model is the wrong size. Each shape has its own source and mark. |
| The product's limits are in their own file. | The Bench's pinned limits file stays as it is. |

## Where Rattle is not used, and why

The brief says Rattle everywhere unless there is a critical reason. These are the exceptions.

| Tool | What it does | Why not Rattle |
| --- | --- | --- |
| `kicad-cli` in Docker | Turns STEP models into triangles | Rattle starts no programs, and tessellating a STEP file needs OpenCascade, a B-rep kernel that has no Rattle port. KiCad is a picture here and judges nothing. |
| three.js | The viewer | Browsers run JavaScript. The viewer only shows files that Rattle wrote. |
| Playwright | The pictures | It drives a browser. |
| Python | Writes the catalogue's files from the research, once | It runs once to write facts, never as a method. The generators are in the session's scratchpad and are not part of the build. |

Everything that decides is in Rattle: the matching of the models, the solids, the mount search, the checks, the bills and the glTF writer. It builds with `rattle_binary` and passes Rattle's theorem and verdict checks.

## How it feeds the simulation and the tests

- The heat room and the product read the same `box` section, so the blocks drawn here are the heat room's blocks, cell by cell (`scene::block_cells` follows `twin/src/heat.rs`). When the heat room changes `clear`, the product follows.
- The insulation check uses `board::distance`, the board's proved rule, and the net kinds the board room gave. The product is therefore held to the same rule as the board, now in three dimensions and against the box.
- The findings are in the twin's own format, so the scorecard and the Bench can read them as another room.
- `product.glb` and `board.glb` are the device's geometry for the whole-home and feeder simulators. Those belong to the session "Whole-stack Rattle integration".

## The plan from here

1. **Fix what the checks found.** That means the board room (J1, J2, C3, the lands' heights) and the heat room (`clear` by kind, the pedestals). The fixes go back through those rooms, then this one runs again.
2. **A room in the twin.** Run `product check` as a twin room after heat, so a release needs it to pass.
3. **Drawings for the shop.** Write the box and lid as STEP (AP214) from the product file: the box is extrusions and pockets, which a small B-rep writer in Rattle can make. Add a 2D drawing with tolerances. This is the largest gap to a buildable device.
4. **Creepage.** Measure the path along surfaces (the board, the pads, the liner) as well as through air, with the pollution degree and material group from the class.
5. **The heat room on the real geometry.** Use this file's pads, with their overhang and holes, and the lid's pedestals, rather than the heat room's own rectangles.
6. **Real images.** Next, path-traced renders from the same glTF, with the maker's colours and anodised and silkscreen textures. After that, photographs of the first built unit beside the renders, as the check that the model is the device.
7. **Variants.** A second product file for another box or another country's cord. No code changes.

## Not done

- No STEP or 2D drawing of the box and lid yet (see the plan).
- Creepage is not measured, only clearance through air.
- Bodies are boxes and rods, not true surfaces; every distance uses the nearest box, which errs short.
- The wire routes are written by hand in the product file. No router finds them, and a wire's bend radius is checked only at the terminals.
- The six holes are in the product's KiCad file, not in the board room's design, so the twin's Gerbers do not have them yet.
- `drawing::kicad::board` still writes a 1.6 mm stack. The product's step corrects it; the drawing crate should take the thickness from the design.
- The terminals' entry sides and heights are marked ?, because their makers' drawings were not read.
- Three parts on the board are not recommended for new designs, with no replacement confirmed (see `BUILD.md`).
- The MC4 order numbers are not confirmed.
