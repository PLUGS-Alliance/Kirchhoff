# The product designer

David, 20 December 2026, on the full product designer: see the whole device, tilt it, open it, see the boards and wiring, and make it "part of the simulation... part of the tests... part of the image", "detailed enough that could be sent and produce a real working device that matches the specification".

This file covers the first working slice, built on 20 December 2026 on the branch `product-designer`, the second run of 21 December (a viewer fast enough for a phone, the fit and insulation checks made to pass, and the box as a machinable STEP model with a drawing for the shop), and the plan from here. `BUILD.md` lists what a fabricator and an assembler need, and what is still missing.

## What it makes today

From the micro-inverter's device file, the board station's log and one new product file, two commands make the following.

| Output | What it is |
| --- | --- |
| `board3d.kicad_pcb` | The released board for KiCad. The stack is 1.0 mm, as the design says, not KiCad's default 1.6 mm. 115 of the 131 parts carry KiCad's own 3D model, each turned and offset onto the land the board station drew. Six mounting holes are added. |
| `board.glb` | KiCad's 3D picture of that board (10.6 MB, 13,330 meshes). It is made again by `make.sh` and is not committed. |
| `board-view.glb` | The same picture, made small for a phone (1.19 MB): 17 meshes, one for each look, with which part each run of triangles belongs to. `board-view-plain.glb` (3.96 MB) is the same without meshopt's squeeze; it is not committed. |
| `product.glb` | The rest of the device, as solids from the product file (0.29 MB; `product-plain.glb`, 0.60 MB, not committed). It holds the machined box and lid, the gasket, the lid's eight screws and the nuts in the rim, the blocks and gap pads that cool the board, and the liner. It also holds the bosses and nylon screws that hold the board down, and the lid's pedestals. It adds two MC4 inputs, a cord grip, an earth stud and a light pipe, and the 16 parts that KiCad has no model for, drawn from their datasheets. It ends with the six wires inside. |
| `bom.csv` | 55 lines covering all 131 parts. Each line gives the maker's order number with its mark: 57 orders known (K), 16 estimated (E) and 12 guessed (?) across the catalogue. The two transformers are listed as made to order, from their TDK core and former. |
| `mechanical.csv` | 24 lines: the box, the screws, the sheets, what goes through the walls, each wire with its cut length, and the ferrules, lugs and label. |
| `findings-fit.json` | Whether the device fits together. |
| `findings-insulation.json` | How far every piece of bare metal stands from the earthed box. |
| `findings-picture.json` | How KiCad's models compare with the datasheets. |
| `labels.json` | What each part is and what to order, for the viewer. |
| `viewer/` | The phone viewer: tilt, open, X-ray, cut away, tap a part to see its order number and what the checks found on it. `make.sh` copies it and its files here; it is not committed. |
| `base.step`, `lid.step` | The box's base and lid as solids a shop can machine from: STEP (ISO 10303-21) under AP214, in millimetres, with true planes and cylinders, written by Rattle from the same facts as everything else. See "The box for the shop". |
| `base-drawing.svg`, `lid-drawing.svg`, `enclosure-drawing.pdf` | The drawing for the shop: one A3 sheet each, at 1:2, with a plan, two sections, a detail at 3:1, a table of every hole and boss and every block or pedestal by its place, the notes and a title block. The PDF is the two sheets printed. |
| `enclosure.json` | What the designer found in its own solids: faces, volume and size. `step-check.mjs` compares OpenCascade's reading with it. |
| `shots/` | Eight pictures, 3200 by 2000 pixels: closed, open, inside, X-ray, cut away, from above, the wire entries and the clearances. They stay private until the checks pass. |

Run it from the repository's root, after the twin's board station:

```
product/make.sh products/micro-inverter.json results/micro-inverter
node product/viewer/shots.mjs results/micro-inverter/product/viewer results/micro-inverter/product/shots
```

The second line draws the pictures for posting, at twice the pixels, with no controls on them. `make.sh` also reads the box's STEP files back through OpenCascade and prints the drawing; set `PLAYWRIGHT` to Playwright's `index.mjs` if Node does not find it beside the repository.

## Speed on a phone

David, 21 December 2026: "it looks reasonable. The one thing I noticed is that it is clearly too slow."

The cause was KiCad's board file. It draws each face of each part as a mesh of its own, 13,330 of them, and three.js asks the graphics chip once for each mesh, twice with the shadow: 26,781 draw calls a frame.

**The target**, chosen here: a mid-range Android phone, a Galaxy A55 or like it, turns the device at 60 frames a second where the phone allows, and never slower than 30; no more than 100 draw calls; no more than 1 MB of our own files before the first picture; the board comes after the box.

**How it is measured**: `product/viewer/perf.mjs` opens the viewer in Chromium sized as a Galaxy A55 (480 by 1040, 2.25 pixels to a point), with its processor slowed four times and the laptop's own graphics chip drawing. It turns the view for 3 seconds, three times, and counts the draw calls, the triangles, the bytes and each frame's time. The machine was shared with other work (load 48 to 85), so single figures vary by about a factor of two; the medians of three runs are below.

| | Before (20 December) | After (21 December) |
| --- | --- | --- |
| Time to the first picture | 23.8 s | 3.1 s |
| Frame, median | 1,667 ms | 16.7 ms, the browser's own 60 a second |
| Frame, slowest in twenty | 2,633 ms | 33 ms in two runs, 83 ms in the first |
| One frame drawn alone | 1,719 ms | 17 ms |
| Draw calls a frame | 26,781 | 79 |
| Triangles a frame | 488,300 | 246,510 |
| Bytes, all | 13.2 MB (1.52 MB compressed in transit) | 2.59 MB (0.72 MB) |
| Bytes before the first picture | 13.2 MB | 1.40 MB (0.33 MB), of which our own 0.45 MB; three.js and the font are the rest |

**What was cut, and what was kept.** The look is the same: the eight pictures were drawn again and match.
- KiCad's meshes are gathered into one for each look (`product/src/lean.rs`): 17 in place of 13,330. Beside each mesh is a list of which part each run of its triangles belongs to, so that a tap still finds its part and a finding still lights it.
- Corners are stored as 16-bit steps of 3.6 µm across the board, so at most 1.8 µm off, and normals as bytes (`product/src/pack.rs`, glTF's KHR_mesh_quantization). Each shared corner is stored once.
- The files are squeezed by EXT_meshopt_compression (`product/src/meshopt.rs`, written from its specification). `product/viewer/meshopt-check.mjs` decodes every view with meshoptimizer's own decoder and compares it with the plain file: corners byte for byte, and triangles as the same faces, some started at another corner. `make.sh` runs it.
- The viewer draws a frame only when something moves, and draws the shadow again only when the box opens or closes. It asks for the board only after the box's first picture. A phone that draws slower than 40 frames a second while turning is drawn half a pixel softer, down to one pixel a point, and sharp again when it stops. Where meshoptimizer's decoder can't run, the viewer loads the -plain files.
- Not done, because not needed: fewer triangles, levels of detail, and leaving out the faces that lie against the board (27,773 triangles, 0.5 MB).

Not measured: a real phone. The figures above are a laptop made to act as one. David's phone is the test that counts.

## Where the facts live

The data model in `DATA-MODEL.md` holds here: code holds methods, files hold facts. The crate `product/` holds no part, no place and no limit.

| File | What it holds |
| --- | --- |
| `products/micro-inverter.json` | A new entity, the **product**: how the box is made, where each screw goes, the pads, the liner, the leads, the mounts, what comes through each wall and the lid, each wire's route, and the loose hardware. Every figure is `[amount, mark, source]`. It names the device file, the catalogue and its own limits. |
| `catalogue/parts/<type>.json` | One file for each part type: 39 on the board, 19 off it. Each has its orders by value (maker, number, mark, source, the date it was read, alternates), its body (the datasheet's dimensions, its height as a figure, and either KiCad's footprint and model or a shape drawn from the datasheet), its mass and notes. This is where `DATA-MODEL.md` puts part types. |
| `catalogue/kicad/` | The 22 KiCad footprints that the models are matched against, with their licence. |
| `requirements/limits/micro-inverter-product.json` | The product's own limits: how far a model may lie off its land, how far a land's height may be off the datasheet's, room under the lid, interference, the fewest mounts, and the thickness of insulation that may stand alone. It is a separate file, so that the Bench's pinned limits file is not changed. |

The device file's `box` and `case` sections still say what the box must be, and the heat station reads them. The product file says how the box is made. When `DATA-MODEL.md` sorts the device file, `box` and `case` should move into the product file. That change goes through the Ops task "Architecture and data model".

## The frame

Every place is in millimetres, measured from the board's corner where its files have x and y at 0:
- x runs along the board.
- y runs down the page, as the board's files draw it.
- "up" runs from the inside face of the box's floor.

The glTF files use metres, with up as y, so `board.glb` sits on `product.glb` after one lift of `box.below`.

## The checks

**Fit** (`findings-fit.json`):
- For each KiCad model, it finds the quarter turn and offset that put KiCad's pads on the land's pads. The middle of each of KiCad's pads must then lie on the land's pad for it, so that the model's lead stands on the copper the part is soldered to. Until 21 December the limit was 0.5 mm between the pads' middles (`fit.model_off`). It failed the shunt R22 at 0.55 mm, where Vishay's land and IPC's for a 2512 differ and both put the part's ends on the copper; the new test scales with the pad.
- The land's height, which the heat station and the lid use, must be at least the datasheet's. For a part that the lid cools through a pad, it must also be within `fit.height_off`.
- No two solids may go into each other, except a wire into what it is joined to.
- It finds the room between the lid and every part without a pad.
- It checks the gap pad's thickness against the gap it fills.
- It checks the light pipe's gap to its lamp, and the lid's thickness where the pipe goes through against the panels the pipe takes.
- Each lid-cooled part must keep its pedestal's whole face, as the heat station has it.
- Each wall must stand at least as far from the board as the heat station's box (`box.side`). A larger box is the cooler one, so the heat station's answer holds for it.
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

## What it finds on 21 December 2026

Fit holds 104 of 105 findings and insulation all 179. On 20 December they held 75 of 83 and 186 of 211. Each fix is a fact in a file or a method that any product gets:

| Finding on 20 December | Fixed by |
| --- | --- |
| Blocks under the board 2.5–3.3 mm from leads that come through it, against 3 and 6 mm (22 parts) | `box.blocks.clear` in the device file from 2.5 to 6 mm, the most that the board's rules ask of any net to earth. The heat station and the product read the same figure. |
| The lid's pedestals over R1 and R2 1.8 and 2.4 mm from C1's and C2's bare cans, against 6 mm | A method: where a pedestal would come nearer to another part's bare can than the rule, it is cut back there and keeps its whole face on its own part below (`scene.rs`, `geom::without`). R1's pedestal narrows to 3.4 by 5.2 mm for the 9 mm next to C1's rim. Taking R1 and R2 off the lid instead was tried: they reached 191 and 197 °C against 180. |
| J1's copper and C4's can 5.66 and 5.4 mm from the left wall, against 6 mm | The left wall stands 6 mm from the board (`box.stand.left`). |
| No room for J2's wires: 2.75 mm against 23.9 mm | The right wall stands 27 mm from the board (`box.stand.right`), and the mains wires run in that strip. The box is 25 mm longer: 274 by 144 mm across its walls, and 302 by 172 mm across its flange, which is 14 mm wide (see the rim nuts below). |
| The light pipe 4.2 mm above the LED, against 1 mm | Bivar makes the PLTR5 in 40 and 48 mm and nothing between. The lid is bored 3.5 mm deep at the pipe, which stands on a 2 mm web in a cup under the lid: 0.7 mm above the LED, and a panel inside the pipe's 1.19 to 2.36 mm. The 3 mm lid was outside that range too. |
| Land heights below the datasheet's: the fuse and the fast diode | The device file's lands: 6.35 mm and 2.5 mm. |
| The SiC diode's land 10.1 % off its datasheet height | The catalogue held the low end of 2.18 to 2.39 mm. It now holds 2.39 mm, the height a pedestal has to clear. |
| KiCad's 2512 0.55 mm off the shunt's land | The model test above. |

Writing the box out for a shop found four more, each now a check of its own in `checks.rs`, and each passes:

| Found while drawing the box | Fixed by |
| --- | --- |
| The rim nuts sat 6 mm from the flange's edge; PEM asks 6.9 mm of a CLS-M4 | The flange is 14 mm (`case.flange`, E), the nuts sit 7 mm out from the wall, and the check measures each nut's hole to the rounded edge: 7 against 6.9. |
| The gasket's hard stop was in `gasket.json`'s words but not in the box | `box.stop`: a land 3.5 mm out from the wall, standing 1 mm above the gasket seat. The check keeps 0.795 mm of land between a nut's hole and the stop's inside edge, against 0.5. |
| The bosses were tapped 5 mm deep in 6 mm of boss and floor, with an M3 x 6 screw | A full thread 4 mm deep, a 2.5 mm tap drill 5 mm deep (ISO 2306), and an M3 x 5 screw: 3.5 mm reaches into the thread, against 4, and 1 mm of floor stays under each, against 1. |
| The bill had a nut and a washer on the lid's stud, but no stud | `lid-stud`, a PEM FHS-M4-8, pressed into the lid. The insulation check counts it as earth. |

**The heat station on the new facts**, run on 21 December with the losses of the circuit run of 19 December: it passes. The tightest parts are U2 at 104.8 °C against 110, the board at 118.3 °C against 130, and D1 at 119 °C against 150. R1's narrowed pedestal adds about 2.4 K per watt, 4 K at 1.8 W, which the heat station does not see; R1 has 59 K of room.

**What still fails**: J1, the panel input. Its pin 2 faces C3 8.5 mm away, and the wire needs 23.3 mm for its 14 mm ferrule and its bend. The board station placed J1 on the left edge, as the device file asks, but turned it with its wire entries along the edge, toward C3. No box change reaches it. Two ways out, both outside this designer:
- The board station turns J1 so its entries face the left edge (a quarter turn), and keeps the ferrule's room in front of every terminal clear. The left wall then stands back as the right one does.
- A terminal on the same land with its wire entry on top. None was found that takes a 2.5 mm² ferrule at 15 A: Weidmüller's LM 5.08/180 is 10 A under UL with 1.5 mm² ferrules, and the 45° ones would still meet C3, which is 40 mm tall.

The picture is still off for 14 types, among them J1's KiCad model, which is of the taller MKDS 3 (18 mm against 9.5 mm). The checks use the datasheets, so this changes only the pictures.

## The box for the shop

The base and the lid are written as solids by `product/src/brep.rs` and `product/src/enclosure.rs`, in Rattle, from the same scene the checks and the viewer use. A machined box is outlines cut to depths, so the solid is a stack of upright prisms (an outline, from one height to another) filled by the even-odd rule, plus round bores through the walls.

- **Faces.** Each piece of each outline stands as a plane or a part of a cylinder. The level faces at each height are the exclusive-or of the outlines that start or stop there, so a piece that two prisms share cancels and no face lies inside the solid. Each level face's loops are chained piece by piece, and each hole is given to the smallest outer loop round it.
- **Bores.** Each bore cuts a round hole in the wall's outer and inner faces and adds its cylinder, in two halves.
- **Proof that it is closed.** Before it writes, the writer checks that every edge is used exactly once in each direction, that no two outlines touch at heights they share, and that each outline keeps its solid on the same side all the way up. A solid that fails any of these is an error, not a file.
- **A second reader.** KiCad's container reads each STEP with OpenCascade, a B-rep kernel the writer shares no code with, and writes its triangles; `step-check.mjs` sums their volume. On 21 December: the base, 250 faces, 289,438.6 mm³ by the designer and 289,396.1 by OpenCascade (0.015 % apart); the lid, 110 faces, 193,709.0 against 193,696.3 (0.007 %). The sizes match to 0.01 mm: 302 by 172 by 49 mm and 302 by 172 by 41.61 mm. Both volumes are positive, so every face points out. The small gap is OpenCascade's flat pieces on the curved faces.

**The drawing** (`product/src/sheet.rs`) is drawn from the same solids. On each sheet:
- **Plan.** Every edge seen from above, dashed where solid above hides it.
- **Sections.** Two sections through the bores and the pedestals, showing the cut face only, hatched.
- **Detail.** A detail at 3:1: on the base, the rim with its gasket seat and hard stop; on the lid, the light pipe's bore, web and cup.
- **Tables.** One gives every hole and boss by X, Y, Z and diameter; the other gives every block or pedestal by its extent and face height.
- **Notes and title block.** The notes cover tolerances, threads, the press-in hardware, the anodising and its masking, and the items to confirm. The title block names the material, the finish, ISO 2768-mK, third-angle projection and "the model governs".

Figures that are not known are in red, both on the sheet and in the table.

**One thing a three-axis mill cannot do as drawn.** Where R1's and R2's pedestals pass C1's and C2's bare cans, they are cut back above their feet. Each foot (P3 and P4, Z 13.2 to 40) is then wider than the neck it hangs from, so it is an undercut seen from the lid's underside. The note asks the shop to cut it with a T-slot or side cutter, or to make each foot a separate block screwed and bonded to its neck, and to say which in the quote.

## Tactical calls

Each was made here, on 20 or 21 December 2026, and is written in the product file with its mark.

| Call | Why |
| --- | --- |
| The box is machined from 6061-T6, black-anodised, with 6 mm corners and a flat 3 mm lid. | The heat station cools the board through blocks that come up from the floor and down from the lid. Only a machined box gives those blocks, and 6061 is the common alloy for it. Anodising is masked where earth has to conduct. |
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
| 21 December: the phone target is a Galaxy A55 class phone at 60 frames a second, at least 30, 100 draw calls, 1 MB of our own files before the first picture. | It is a mid-range Android phone sold now. Draw calls, not triangles, were what made the viewer slow. |
| 21 December: blocks keep 6 mm from every pin, not each pin's own distance by its net. | One figure that the heat station already reads; the heat station passes with it. By net would keep more block under the mains parts, if heat ever needs it. |
| 21 December: the right wall stands 27 mm from the board, not 4. | J2 faces the wall, and its wires need 23.9 mm straight. Turning J2 is the board station's call. |
| 21 December: pedestals are cut back from other parts' cans, and thinner pieces than 2 mm are left out (`pedestals.least`). | A 6 mm end mill leaves a wall about 3 times as tall as it is thick. |
| 21 December: the light pipe is sunk in the lid, not swapped. | Bivar's PLTR5 is a part we have read; VCC's LCS at 1.77 in would need a 1.5 mm boss on the lid and an order number worked out from its pattern. |
| 21 December: the eight lid screws are spread over the longer box, 108.5 mm apart on the long sides. | The device file says eight. A ninth and tenth would bring them to 72 mm; that is for the shop to say with the gasket. |
| 21 December: the flange is 14 mm, not 12. | PEM's 6.9 mm from a CLS-M4's hole to an edge, with the nut 7 mm out from the wall. |
| 21 December: the hard stop is a land 3.5 mm out from the wall, 1 mm above the gasket seat, held to ±0.05 mm. | The gasket is 1.6 mm squeezed to 1 mm. The land is on the outside of the gasket, so the stop also keeps the gasket from being pushed out. |
| 21 December: bosses get a full M3 thread 4 mm deep and a 5 mm tap drill, with an M3 x 5 nylon screw. | The boss and the floor together are 6 mm. A deeper drill would leave less than 1 mm of floor, or go through. |
| 21 December: clinch nuts and studs are pressed in after anodising, and the anodising is masked where earth bonds. | Anodising is an insulator; the press-in parts then bite bare metal, and the bond wire's ring meets bare metal at both ends. |
| 21 December: the drawing gives places in tables, not chains of dimensions, and says that the STEP model governs. | A shop cuts this from the model with CAM. The drawing carries what the model cannot: tolerances, threads, hardware, finish and what is still to confirm. |
| 21 December: inside corners of blocks and pedestals, in plan, may be R 3. | They are drawn sharp. A point 6 mm from both sides of a corner is at least 6.7 mm from an R 3 fillet in it, so the clearance holds with a 6 mm cutter. |
| 21 December: the pedestal undercut is left to the shop's quote, with two ways named. | Narrowing the feet would cost R1 and R2 heat room that the heat station has not measured; a separate foot is ordinary practice. |

## Where Rattle is not used, and why

The brief says Rattle everywhere unless there is a critical reason. These are the exceptions.

| Tool | What it does | Why not Rattle |
| --- | --- | --- |
| `kicad-cli` in Docker | Turns STEP models into triangles | Rattle starts no programs, and tessellating a STEP file needs OpenCascade, a B-rep kernel that has no Rattle port. KiCad is a picture here and judges nothing. |
| three.js | The viewer | Browsers run JavaScript. The viewer only shows files that Rattle wrote. |
| Playwright | The pictures | It drives a browser. |
| Python | Writes the catalogue's files from the research, once | It runs once to write facts, never as a method. The generators are in the session's scratchpad and are not part of the build. |
| meshoptimizer's decoder (`product/viewer/vendor/meshopt`, MIT) | Unsqueezes the 3D files in the browser | It is WebAssembly that the browser runs. The encoder that writes the files is ours, in Rattle. |
| Node and Playwright | `perf.mjs` measures the viewer; `meshopt-check.mjs` decodes the squeezed files and compares them | They drive a browser and run its decoder. They judge only the picture's files. |
| `kicad-cli` in Docker, with `step-check.mjs` | Reads the box's STEP files back with OpenCascade and compares their volume and size with the designer's | It is a second reader with no code in common with ours. A yardstick, never the writer. |
| Playwright | `drawing-pdf.mjs` prints the two SVG sheets as one PDF | It drives a browser's print. The sheets are written in Rattle. |

Everything that decides is in Rattle: the matching of the models, the solids, the mount search, the checks, the bills, the glTF writer, the STEP writer and the drawing. It builds with `rattle_binary` and passes Rattle's theorem and verdict checks.

## How it feeds the simulation and the tests

- The heat station and the product read the same `box` section, so the blocks drawn here are the heat station's blocks, cell by cell (`scene::block_cells` follows `twin/src/heat.rs`). When the heat station changes `clear`, the product follows.
- The insulation check uses `board::distance`, the board's proved rule, and the net kinds the board station gave. The product is therefore held to the same rule as the board, now in three dimensions and against the box.
- The findings are in the twin's own format, so the scorecard and the Bench can read them as another room.
- `product.glb` and `board.glb` are the device's geometry for the whole-home and feeder simulators. Those belong to the session "Whole-stack Rattle integration".

## Revision B, for a robot

David, 22 December 2026, said yes to a revision that a robot can build, drawn beside the first. Revision A (`products/micro-inverter.json`) stays as it is. Revision B is `products/micro-inverter-b.json` and `devices/micro-inverter-b.json`. The circuit is the same but for the two terminals. No device class is settled by either. `cell apart` checks that the two device files differ in 15 named places and nowhere else, and that the two changed parts sit on the same nets by the same pins.

| | Revision A | Revision B | Why |
| --- | --- | --- | --- |
| Leads to the board | four bare ends under screw terminals | two pluggable connectors (Phoenix MSTBVA and GMSTBVA), pushed straight down | a wire end that has to go into a hole from the side, and a screw that has to turn while it is held, take two hands. A plug is one push of about 16 N |
| Space at the left wall | 6 mm from the board | 40 mm | A's panel connectors reach 19 mm over the board, so the board has to go in tilted and slide under them. B's board goes straight down |
| What holds the board | six nylon M3 screws | six nylon pins that it drops over, and six nylon tubes under the lid that hold it down | no screw to drive inside the box. Snap posts were drawn and dropped: the gap pads push back all the time, with up to 175 N by the sum of their area, stiffness and tolerance (E), and a nylon snap creeps under a steady push. The tubes hold the board for as long as the lid is on |
| The lid's earth | a stud, two rings and an 18 mm wire that joins the lid to the box | a toothed washer on each lid screw, through a bare spot on the lid | the wire has to be bolted with the lid half open, and at teardown it holds the lid. **Not proven:** a lab has to measure 0.1 ohm or less at 10 A, new and after corrosion |
| Lid screws | eight, M4 | eight, M4, with the washer captive | four would do for a stiff lid, but by hand calculation the lid bows 1.2 mm between them and the gasket opens. Eight leave about 0.1 mm |
| Where a plug waits | - | a nylon clip beside each header | the robot has to find the plug where it was left, and at teardown it needs a place for it |
| Connectors, cord grip, cord and earth ring | fitted in the box, by hand | the same, by a harness shop, with the leads ending in plugs | this **moves** the two-handed work to a bench. It does not remove it |
| Soldering | at the board's assembler | the same | solder stays out of the cell: it needs heat, fumes and a check by X-ray or camera, and the board's assembler has all three |

What the checks say of revision B on 22 December 2026:

| Check | Revision A | Revision B |
| --- | --- | --- |
| Fit | 104 of 105 (a lead's entry into J1) | 109 of 109 |
| Insulation | 179 of 179 | 179 of 179 |
| Bill | 55 lines, none without an order number | the same |
| STEP read again by OpenCascade | within 0.02 % | within 0.02 % |
| KiCad's stock models against the datasheets | 14 of 29 differ by over 10 % | 15 of 30; the new ones are the two headers, which are drawn with their plugs in |
| Pieces that the cell handles, and kinds of step | 38 and 7, three of them two-handed | 8 and 4, none two-handed, all from above |
| Mass | 1,730 g | about 1,860 g: 1,739 g by the materials station, which takes the box from the device file and does not see that it is longer, and 121 g for that by the solids |
| Circuit, by ngspice | passes | passes: the longest island 49.9 of 160 ms, distortion 4.46 of 5 % |
| Heat, 50 °C air | passes, D1 at 139.3 of 150 °C | the same to a tenth of a degree. The station does not see the longer box, which can only run cooler. **Both only with pads that touch: open gap 33** |
| Program, relays, voltage jumps, sun, houses, current | pass | pass, in the tenth-size runs but for the program, which ran whole |
| Trip after the grid is lost, the full run | passes: 78.4 ms at most in 15,232 islands, of 160 | the same figures |

What it costs: the box is 34 mm longer inside at the left and needs about 121 g more aluminium before machining. The simulated quotes of `cell/` come to US$387 a unit against US$370, for 100 units; every price there is invented.

What a robot did with both is in `results/cell/README.md`.

## The plan from here

1. **Turn J1.** The board station turns J1 so its wires come in from the left edge, and keeps room in front of every terminal's entry. Then the left wall stands back as the right one does, and fit passes.
2. **A room in the twin.** Run `product check` as a twin room after heat, so a release needs it to pass.
3. **A shop's read of the box.** Send `base.step`, `lid.step` and `enclosure-drawing.pdf` for a pilot quote once the items in red are confirmed: PEM's CLS hole and edge, Stäubli's MC4 hole, the light pipe's length, and the shop's answer on the pedestal undercut.
4. **Creepage.** Measure the path along surfaces (the board, the pads, the liner) as well as through air, with the pollution degree and material group from the class.
5. **The heat station on the real geometry.** Use this file's pads, with their overhang and holes, and the lid's pedestals, rather than the heat station's own rectangles.
6. **Real images.** Next, path-traced renders from the same glTF, with the maker's colours and anodised and silkscreen textures. After that, photographs of the first built unit beside the renders, as the check that the model is the device.
7. **Variants.** A second product file for another box or another country's cord. No code changes.

## Not done

- The drawing places features by tables and the model. It has no tolerance stack-up study and no geometric tolerances beyond flatness on the faces that press.
- The STEP holds the box and lid only, not their hardware or the assembly.
- Creepage is not measured, only clearance through air.
- Bodies are boxes and rods, not true surfaces; every distance uses the nearest box, which errs short.
- The wire routes are written by hand in the product file. No router finds them, and a wire's bend radius is checked only at the terminals.
- The six holes are in the product's KiCad file, not in the board station's design, so the twin's Gerbers do not have them yet.
- `drawing::kicad::board` still writes a 1.6 mm stack. The product's step corrects it; the drawing crate should take the thickness from the design.
- The terminals' entry sides and heights are marked ?, because their makers' drawings were not read.
- The heat station was run on 21 December with the circuit's losses of 19 December, the newest on disk; the circuit station was not run again.
- The heat station keeps its own box, 4 mm round the board; the product's is larger on two sides. The heat station's answer is the warmer one, so it holds, but it is not the product's box.
- The light pipe's length is taken from under its head, as Bivar's drawing shows it; the words of the datasheet do not say so. Check it on the first lid.
- Three parts on the board are not recommended for new designs, with no replacement confirmed (see `BUILD.md`).
- The MC4 order numbers are not confirmed.
