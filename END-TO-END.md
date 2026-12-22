# The chain end to end: what runs on what, 21 December 2026

David asked for stock to be taken of the whole chain, from the parts on a board up to the country, against the aim that all of it is written in Rattle. The end state is in three plans: `STACK.md` (on `main` since the evening of 21 December), [`PROOF.md`](PROOF.md) and [`DATA-MODEL.md`](DATA-MODEL.md).

**The finding.** About 90 % of the code on `main` is Rattle: 105,600 of 117,000 lines that aren't blank. The two ends of the chain are the weak part. At the bottom, Rust's compiler makes the chip's program and ngspice does the circuit physics. At the top, the feeder, the city, the province and the country are simple sums, with no power flow.

Three words, used strictly:

- **Proved:** the code keeps a written specification.
- **Checked:** it can't corrupt memory. Most of the code is only this.
- **Neither:** it is tested, or it is an outside tool.

## Since then: 22 December 2026

- **Merged into `main` on the evening of 21 December:** `cortex-core` (the chip from a file) and the house's heat. The table
  below is as it stood before that.
- **The program's wait lasts now** (branch `converter-wait`). The compiler had shortened the wait before a converter is
  switched on. The built image holds it, and a planted case shows that our own core catches a short one. All 54 planted cases
  ran on both chip models: 48 right ([`firmware_planted/`](firmware_planted/README.md)).
- **Devices other than the micro-inverter** (branch `rigs`, which holds `converter-wait` too). A class file names its rig and
  its program. A smart plug goes through load, relay and heat stations of its own, and the gates ask it for its own six
  functions. A battery's nets need a fuse, with the proof. Another power topology is refused by its name wherever it would have been
  taken for a flyback.
- **Not there yet:** one power topology is modelled. A half-bridge or a battery's converter needs its own rig, decks and
  builder. A whole device can't be graded a pass (`GAPS.md` 32).

## Every link

| Link | Runs on today | Branch | State |
|---|---|---|---|
| Part data | JSON files, read by Rattle | `main` | Neither: facts, each with a source |
| Board and wiring rules | Rattle | `main` | Proved |
| Placement and routing | Rattle, KiCad as referee | `main` | Checked. Proved code judges the answer |
| Circuit physics | ngspice, an outside tool, in Docker | `main` | Neither. Rattle judges its answer |
| Heat in the box | Rattle | `main` | Checked |
| Firmware: control code | Rattle, turned into chip code by Rust's compiler | `main` | Trip guard proved, the rest checked |
| Firmware: kernel and drivers | Rust | `main` | Neither: tested |
| Chip | Rattle, one STM32G431 written into the code | `main` | Checked, Renode as referee |
| Processor and the G431's parts, from a chip file | Rattle ([`cortex/`](cortex/README.md)) | `cortex-core`, not merged | Checked. Renode is the referee for the processor, timers, ports and converters, and nothing outside is for the clocks, supply, flash and amplifier. The device's own program runs on it, its bench doesn't yet |
| Whole device | Rattle | `main`. The Hydro-Québec trip work is on `hq-jump`, not merged | Checked |
| Box and product files | Rattle and JavaScript | `main`. The mains cord is on `product-cord`, not merged | Checked, apart from the JavaScript |
| Bench and stages 1 to 5 | Rattle, and 20 Python files (3,057 lines). 16 of them are gone on `whole-bench`, not merged | `main` | Gates and score formula proved, most of the rest checked. About 45 programs that start others have proofs off |
| House: wiring and breakers | Rattle | `main` | Checked |
| House: heat, sun, heat pump | Rattle | `main`, merged on the evening of 21 December | Heat law proved, the rest checked. 16 of 16 cases match GridLAB-D |
| Feeder | Rattle: one formula on one leg | `main` | Checked |
| City | Rattle: one load and one fleet | `main` | Checked |
| Province | Rattle: drawn events, no grid dynamics | `main` | Checked |
| Country | Rattle, on yields from PLUGS's own models | `main` | Checked |
| Pages a person opens | JavaScript, written out by Rattle | `main` | Neither |
| Starting other programs | Rattle, through the C library | `main` | Neither: proofs are off |

## Against the plans

- **STACK.md:** 2 of 15 slices are done, the house's heat and its weather. Slice 13, Renode on our chip, is part done: it runs, and ST's manual was read on 21 December for the parts that the device uses.
- **PROOF.md:** its largest gap is as it was. Rattle can't make code for the chip, and there is no formal model of the processor.
- **DATA-MODEL.md:** shared facts now have one home each. Still to do: split the device file, give each station a file, and check graders for hard-coded names. On `main` the chip is code, where the plan wants a file. On `cortex-core` it is a file. What is hard-coded to the micro-inverter is the subject of the branch `class-profiles-audit`, and not of this note.

## What is left, in order

1. **A general processor.** Done as far as Renode can referee it, on `cortex-core`: the core, the interrupt controller, the protection unit and the watchdog, on three chip files.
2. **The chip's other parts as kinds.** The parts are written, on `cortex-core`: clocks, supply, flash, ports, timers, converters and amplifier, so the G431 is a file. Left: join the device's bench to it, run every station on both chips side by side, and then `chip/` goes. The first run already found something: the device's program switches a converter on too soon after its calibration.
3. **Merge what waits:** `whole-bench` (16 Python files gone), `hq-jump`, `product-cord` and `cortex-core`. `whole-stack` (the house) is merged. A trial merge of each into `main` showed clashing lines only for `whole-stack`, and `consolidate-dec21` has that one settled. None was built after the trial.
4. **The device file split** as DATA-MODEL.md sorts it, and each station in a file. A second class of device needs this.
5. **A sparse matrix solver.** The feeder and the circuit both need it.
6. **The feeder's power flow,** checked against OpenDSS on the IEEE test feeders.
7. **Houses with real equipment on that feeder,** then a city made of feeders.
8. **The circuit solver,** checked against ngspice. After it, no verdict on a device needs an outside program.
9. **Province and country:** power flow, least-cost dispatch, and frequency after a trip.
10. **Firmware all the way down.** The kernel and drivers in Rattle, a formal model of the processor, and a Rattle backend for the chip. This is the longest item.
11. **Proofs for the verdicts** of the device's stations, so that a pass means what its specification says.

**Why this order.** Items 1 and 2 come first because the chip is the one link that no file can change today, and every other device will have another chip. Item 3 is cheap and gets dearer each day that it waits. Item 5 comes before 6 and 8 because both stand on it. The feeder comes before the circuit because ngspice already gives sound answers there, while nothing gives a feeder's.

Two things stay outside on purpose. The referees (Renode, ngspice, GridLAB-D, OpenDSS and KiCad) are only worth having because we didn't write them. The pages stay in JavaScript because a phone's browser runs it.

STACK.md puts its slices 2 to 14 at 33 to 48 working sessions (E).
