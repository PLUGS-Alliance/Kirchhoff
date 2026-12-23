# What it takes to build the micro-inverter

The status on 20 December 2026: what a board house, an assembler, a machine shop, a winding house and the person who closes the box each need to make one micro-inverter that matches the specification. It says which of these the twin and the product designer already write, and which are still missing. `PRODUCT.md` says how the files are made.

Have: written and checked. Draft: written, but not yet fit to send. Missing: not written.

## The board house

| Needs | Status | Where |
| --- | --- | --- |
| Copper, mask, paste, silkscreen and outline as Gerbers | Have | `results/micro-inverter/factory/*.gbr`, from the twin's factory room |
| Plated drill file | Have | `micro-inverter-250-PTH.drl` |
| Unplated drill file for the six mounting holes | Missing | The holes exist only in the product's KiCad file (`board3d.kicad_pcb`). The board room has to take them in, so that the factory room drills them. |
| Stack-up: 1.0 mm FR-4, 70 µm copper both sides | Have | `box.board` and `box.copper` in the device file. Put it in the fab note. The drawing crate's KiCad file still says 1.6 mm (see `PRODUCT.md`, "Not done"). |
| Fab note: material, finish, mask colour, tolerances, IPC class | Missing | No file names the mask's colour or the pads' finish. |

## The assembler

| Needs | Status | Where |
| --- | --- | --- |
| Bill of materials with makers' order numbers | Draft | `results/micro-inverter/product/bom.csv`: 55 lines covering all 131 parts. Eight lines need a decision first (below). |
| Placement file | Have | `micro-inverter-250-placement.csv` |
| 3D board for checking against the parts | Have | `board3d.kicad_pcb`, `board.glb` |
| Assembly drawing | Missing | |

Bill lines to settle before an order:

| Parts | Why |
| --- | --- |
| C9, C10 (TDK C3225X7R2E104M200AE, 100 nF 250 V) | TDK marks it not for new designs, and no replacement is confirmed. |
| C35, C36 (18 pF C0G 0603) | Obsolete or not for new designs at two makers. KEMET C0603C180J5GACTU is confirmed only on distributor pages. |
| C5–C8, C14 (4.7 µF 100 V X7S) and C11, C15, C19, C20, C38 (10 µF 25 V X7R) | DC bias cuts their capacitance at the working voltage. Check each against its maker's curve. |
| U1, U4, U5 | The device file's UCC21520DW is obsolete. The order uses UCC21520DWR. |
| C23, C24, C42 | The device file's B32922C3334K000 does not exist. The order uses B32922D3334K000, which is 0.5 mm wider and taller. |
| C39, C40, C41 | The device file's Murata numbers are blank or not for new designs. The order uses DE1E3RA472 and DE1E3RA222, which differ in size. |
| F1 | The device file names the 5 × 20 mm cartridge. The order uses the axial 021506.3MXEP, whose 21.5 mm body needs a land pitch of 25.4 mm, not 22.5 mm. |
| J1 | Phoenix's data sheet for 1888687 was read on 22 December 2026: it stands 15.0 mm above the board. The land's 18.5 mm counts the pin, and the 9.5 mm that distributors give is its depth. |
| Q1, Q2, T1, T2, F1, R1, R2, U1, U4, U5 | **Do not order the board.** These parts do not sit on their lands (`PRODUCT.md`, "The parts, and whether each sits on its land"). |

## The winding house (T1, T2)

| Needs | Status | Where |
| --- | --- | --- |
| Core and former | Have, K | TDK B65879B0000R097 (PQ 32/30, N97) and former B65880E2012D001 |
| Core gapped to AL 216 nH | Missing | No such catalogue part. TDK sets a gap code on request. |
| Winding specification: turns, wire, layers, tape, pins, insulation, tests | Draft | `winding` in `catalogue/parts/flyback.json` and `flyback-sense.json`. Pins, tape and tests are a proposal marked ?. |
| Winding drawing and hipot level | Missing | |

## The machine shop (box and lid)

| Needs | Status | Where |
| --- | --- | --- |
| Material, finish, masking | Have | `box.made` and `box.finish` in the product file |
| Every dimension: walls, floor, flange, rim, corners, screw places, blocks, bosses, pedestals, holes for the inputs | Have, as data | The device file's `box` and `case`, and the product file. The blocks follow the heat room, cell by cell. |
| A STEP model of the base and the lid | Have, rev 0 | `base.step` and `lid.step`: AP214 solids, closed and checked by OpenCascade to 0.015 % of their volume. The MC4 and rim nut holes wait on their makers' drawings (in red on the drawing). |
| A 2D drawing with tolerances and thread callouts | Draft | `enclosure-drawing.pdf`, two A3 sheets. It is not fit to send until the items in red are confirmed and a shop answers on the lid's pedestal undercut (`PRODUCT.md`, "The box for the shop"). |
| Clinch nuts (PEM CLS-M4-1, ×8) and earth stud (PEM FHS-M4-12) pressed in | Have | `mechanical.csv` |

## Putting it together

| Needs | Status | Where |
| --- | --- | --- |
| Hardware list | Have | `mechanical.csv`: screws, nuts, gasket, gap pad, liner, MC4 inputs, cord grip, earth stud, light pipe, ferrules, lugs, washers, label |
| Wire list with cut lengths | Have | `mechanical.csv`: PV+ 159 mm, PV- 180 mm, L 87 mm, N 92 mm, G 44 mm, lid bond 39 mm, each 20 mm over the laid length |
| Wire routes | Draft | Point by point in the product file. The routes into J1 and J2 do not fit yet (see below). |
| Order of assembly, torque values, hipot and earth-bond test | Missing | |
| Rating label | Missing | The label stock is chosen (Brady B-423). The text comes from the class specification. |

## What the checks still fail

These must pass before anything is ordered. `PRODUCT.md` has the figures.

1. The blocks under the board are cut back only 2.5 mm from leads that come through it. The board's rule asks for 3 mm on the mains side and 6 mm on the panel side. The heat room has to change.
2. The lid's pedestals over R1 and R2 come within 1.8 and 2.4 mm of C1's and C2's cans, against 6 mm.
3. J1's panel copper is 5.66 mm from the left wall, against 6 mm.
4. The wires have no room to go into J1 (8.5 mm in front of the entry) or J2 (2.75 mm), against about 24 mm.
5. The light pipe is 4 mm short.
6. The fuse's and the fast diode's lands are lower than the parts.

## Beyond this file

Firmware is the twin's firmware room. The tests of a built unit are the Bench's. Certification to the class's standards needs a lab. None of these is the product designer's work. Each is listed here so that the full path to a device is visible in one place.
