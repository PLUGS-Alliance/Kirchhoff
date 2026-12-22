# Where proof stops, and what closing each gap takes

David's aim, 20 December 2026: "I want this entire system to be built in rattle and controlled by us, and to be replicated best with what is available in public research, all proven down to byte rattle."

This file says where Kirchhoff stands against that aim, layer by layer, and names what each gap needs. A layer is proved when Rattle checks its code against a written specification, down to the bytes that run. A layer is checked when Rattle proves only that it is memory-safe, that it does not overflow, or that it does not panic. A layer is tested when it is tested and nothing more.

## The layers

| Layer | Size | State today | What closing it takes |
| --- | --- | --- | --- |
| **The specifications themselves** | PLUGS's class file (prose), `requirements/limits/` (our reading of it), about 1,000 lines of `specs/` | Read by people. A wrong specification still proves | A `limits` block in each row of PLUGS's class file, which is David's call on its format. Each limit traced to its clause in the standard, through the Atlas. Review by a qualified person |
| **Board, circuit, units** | 2,100 lines of code, 900 of specification, 2,650 of proof | **Proved**: distances, copper against schematic and fuse, wiring, insulation, voltage limits, exact units | Done for what the specifications say. Widen the specifications as the device grows |
| **The control code's trip guard** | part of `control/` | **Proved**: it never misses a trip and never trips falsely, as `control/specs/Lib.antt` defines those | Done for what the specification says |
| **The rest of the control code** (`wave`, `track`, `relay`, `jump`) | about 1,000 lines | **Checked**: proved not to panic or overflow | A specification of what the program promises about the current it asks for and when the relays move, stated over the reals, and a proof that the code meets it |
| **The firmware's bytes on the chip** | 750 lines, plus the control code | **Tested**. Rattle makes code for x86-64 Linux only, so Rust's compiler makes the Thumb code for the STM32G431. The firmware station runs both compilers' versions side by side at every tick | A Thumb-2 backend for Rattle, with a formal model of the Armv7-M processor, as Rattle has for x86. Arm publishes its architecture in a machine-readable language (A. Reid, "Trustworthy specifications of ARM v8-A and v8-M system level architecture", FMCAD 2016) |
| **The chip model** (`chip/`) | 3,050 lines | **Checked**. It runs the firmware's bytes, and it is tested | A proof that the model implements the processor's formal semantics. The same model would serve the Thumb-2 backend |
| **The twin's test stations** (`twin/`) | 8,600 lines | **Checked**. Rattle's Rust dialect, built by Rattle's compiler | For each station, a specification of what its verdict means (a figure against a limit), and a proof of the verdict layer. For the physics in it, equations over the reals with the float code proved against them, as Rattle's ray tracer does |
| **The drawing and the layout search** (`drawing/`, `layout/`) | 5,200 lines | **Checked**. Their output is judged by the proved `board` and `circuit` crates | Little: a proved checker of the answer is enough, and a search need not be proved. This is the pattern of certifying algorithms (R. McConnell, K. Mehlhorn, S. Näher, P. Schweitzer, "Certifying algorithms", Computer Science Review 5(2), 2011) |
| **Reading device files and JSON, the MCP server** (`device/`, `json/`, `server/`) | 1,150 lines | **Checked**. In the server's session (`server/session/src/session.rt`) **proved**: a call refused by the rules leaves the session as it was, no refused call changes the board or the log, and a call adds at most one line to the log | Specifications against RFC 8259 for JSON and against the device file's own schema, then proofs. For the server, a proof that its session does no IO but its log and its files |
| **The Bench and the stages** | 13,900 lines of Python | **Tested**. Not Rattle | The port in [BENCH-IN-RATTLE.md](BENCH-IN-RATTLE.md). Started 20 December: the specification loader, the builder, and the gates and the score |
| **Starting other programs** (the `run` crate) | new | Rattle's library can't start a program, so `run` calls libc's `posix_spawnp`. Rattle takes that call's contract as an axiom | A process start in Rattle's own library, specified over its model of Linux |
| **The simulators**: ngspice, and the ones the stages will need (Renode, OpenModelica, EnergyPlus, OpenDSS) | outside programs | Trusted. ngspice runs in KiCad's Docker image | A separate session, "Whole-stack Rattle integration", owns mapping and porting them into Rattle on its own branch. Until then, a proved checker of each answer: a circuit's answer can be checked against Kirchhoff's laws and each part's equation more easily than it can be found |
| **Rattle itself** | the compiler and AnTT | A research preview, as its README says. Its front end, from source to its intermediate form, is trusted. AnTT's checker is not verified. Proofs end at a model of x86 and Linux that is tested against the real ones, not proved | Outside PLUGS's hands. Track Rattle's releases and its threat model |
| **The world** | | No proof can show that a model matches a real unit | Measurement: stages 4 and 5 in a lab, the loop review, and a mark (K, E or ?) and a source on every figure |

## What "down to the bytes" means here

For a proved crate, the code is proved against its specification over Rattle's intermediate form (MIR), and Rattle's backend proves that the x86 bytes it emits do what that form does. The step from source to MIR is trusted. So a proved verdict on the board's distances holds in the binary that gives it, as far as Rattle's own trust base goes.

Three things still stand between that and the whole system:

1. Most of the code is checked, not proved. The order in [BENCH-IN-RATTLE.md](BENCH-IN-RATTLE.md) starts with the parts that decide a score.
2. The chip's bytes come from Rust's compiler, not Rattle's.
3. The simulators are other people's programs.

## Mathematics and sources for the pieces being ported

Each Rattle crate's README states the mathematics it implements and its sources, and a "Not done yet" list. The main ones:

| Piece | Mathematics | Source |
| --- | --- | --- |
| The score | what the safety rows leave (1 or 0.95; until version 2 of the Bench, completeness) × a weighted geometric mean of five figures, each against the reference | multi-attribute value theory (R. Keeney and H. Raiffa, *Decisions with Multiple Objectives*, 1976). The UN's Human Development Index has used a geometric mean since 2010 |
| The gates and the builder | a netlist as a graph; each gate is a property of the graph, such as reachability from the panel to the mains through a contact | graph search |
| The pin check | SHA-256 | NIST FIPS 180-4 |
| Device files | JSON | IETF RFC 8259 |
| The circuit stations | modified nodal analysis, as SPICE solves a circuit | C.-W. Ho, A. Ruehli, P. Brennan, "The modified nodal approach to network analysis", IEEE Transactions on Circuits and Systems 22(6), 1975; L. Nagel, SPICE2, UC Berkeley ERL M520, 1975 |
| Distortion and noise | the discrete Fourier transform | J. Cooley and J. Tukey, "An algorithm for the machine calculation of complex Fourier series", Mathematics of Computation 19, 1965 |
| The stages' draws | pseudo-random numbers and percentiles of a sample | M. O'Neill, "PCG: A family of simple fast space-efficient statistically good algorithms for random number generation", Harvey Mudd College HMC-CS-2014-0905, 2014; R. Hyndman and Y. Fan, "Sample quantiles in statistical packages", The American Statistician 50(4), 1996 |

The limits come from standards, through the class specification: the utility's interconnection rules for trip times, and the product standards for touch current, insulation and emissions. Each row of `requirements/limits/micro-inverter.json` names its source.
