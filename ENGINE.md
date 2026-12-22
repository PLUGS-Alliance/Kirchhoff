# One engine: design, specification and grader apart

See also [PROOF.md](PROOF.md), where proof stops in each layer, and [BENCH-IN-RATTLE.md](BENCH-IN-RATTLE.md), the move of the Bench to Rattle.

The Bench grades a design against one revision of a class specification. Three inputs meet there, and each now lives in one place:

| Input | Where it lives | What reads it |
| --- | --- | --- |
| The design | a device file (`devices/*.json`) or a hand-in that [`family/`](family/README.md) builds into one, by [`bench/family.json`](bench/family.json) | the twin and the Bench's stations |
| The specification | PLUGS's class file, pinned by commit and sha256 in [`requirements/specification.json`](requirements/specification.json); our reading of it as figures, in [`requirements/limits/micro-inverter.json`](requirements/limits/micro-inverter.json) | the Specification port, [`spec/`](spec/README.md) (and `bench/spec.py`, its Python twin, until 21 December 2026), which checks the pin and gives every grader its limits |
| The grader | the twin's test stations and design checks (`twin/src/`), the circuit stations (`circuit_stations/`), the gates (`gates/`), the stages (`place/`, `lifecycle/`) | the engine, [`engine/`](engine/README.md): `//engine:grade`, one call for any design |

```
bazel build --disk_cache=$HOME/.cache/kirchhoff-disk-cache //spec //engine:grade //engine:score //engine:mcp //twin
bazel-bin/spec/spec check                                     # the pin, PLUGS's files and the limits file agree
bazel-bin/spec/spec limits --profile hydro-quebec             # every limit under one profile
bazel-bin/engine/grade --list                                 # the profiles and the stations
bazel-bin/engine/grade bench/reference.json out/ref           # a hand-in, under the default profile
bazel-bin/engine/grade devices/micro-inverter.json out/dev --profile fortisalberta --stations trip-quick,relay-quick
bazel-bin/engine/score bench/reference.json out/ref           # a hand-in's score alone, as bench/score.py gave it
bazel-bin/engine/mcp                                          # the same, as an MCP server over standard input and output
```

Run them from the repository's root. They took the place of `bench/grade.py`, `bench/score.py` and `bench/mcp.py` on
21 December 2026.

## What each part may hold

- **A design says what it is and what it carries.** Its parts, nets, figures and the settings its program holds for each profile. It holds no limit it is judged against. The Specification port (`spec/`) refuses a design file that brings its own `rules`.
- **The specification says what is asked.** Every limit has a key, a value with its mark (K known, E estimated, ? a guess), its source, and the row of the class it comes from (H1 to H20, M1 to M12, C1 to C14). A limit that no row sets is marked `ours` with its reason; a condition of a test is marked `method`. A profile is one utility's column of the class's `settings_by_utility`, over the class's figures.
- **The grader holds no limit.** It reads each one through `L(key)` under the run's profile. A key the specification lacks is refused, never guessed.

Every score's stamp names the Specification revision, the limits file by hash, the profile, the test list, the graders, the pool and the weights.

## Where they were tied together, and what changed

The audit of 20 December 2026 found that no grader read the class specification. The limits lived in two places that could disagree: 37 in the design file, which the twin read, and about 32 constants in the Python Bench, which ignored them. No API or MCP graded a design.

| Coupling | Now |
| --- | --- |
| 37 limits inside the design file, copied into every hand-in | moved to `requirements/limits/`; the twin reads them from the design composed with the specification (`spec compose`, `bazel-bin/spec/spec`) |
| About 32 limits as constants in `bench/stations.py`, `score.py`, `judge.py`, `complete.py` and stage 4 | read from the limits file by key |
| The class specification stamped by name, its hash never checked | checked by sha256 against PLUGS's repository at the pinned commit; a mismatch is refused |
| One utility's settings (BC Hydro) | four profiles, each from its utility's text as the class records it |
| The family's board carved out by the reference's part names in code | the family is data, `bench/family.json`, with the board's parts listed once |
| The chip's clock typed in as 170 MHz | read from the design's `chip.clock` |
| A Y-capacitor check that knew the panel's side by the reference's net names | the panel's side found from the circuit |
| A rule on the bulk capacitors that the builder enforced and the brief never said | said in the brief |
| No call that grades a design | `bench/grade.py`, and `bench/mcp.py` over MCP; since 21 December 2026 `//engine:grade` and `//engine:mcp` |

## What is still tied, and what it would take

| Coupling | What breaks | What it would take |
| --- | --- | --- |
| The twin's circuit station finds parts by the reference's designators (`answer.rs`). Since 22 December 2026 the chip and firmware stations find them by net (`twin/src/program.rs`) | they can't judge a hand-in or a second design, so a hand-in goes through 11 stations and not 21 | find parts by kind and net in Rust, as the Python stations do (medium to large) |
| The twin's rig knows one relay in each line, so the engine's trip adapter rewrites a hand-in to fit, as `bench/score.py` did | a design with a fuse in the line is judged as a wire | the rig takes any number of relays and fuses in the lines (Rust, medium) |
| One power topology and one control program: the family, the decks, the rig and `control/src/wave.rt`. The class names both since 22 December 2026, and the builder, the decks and the twin refuse another by its name | another power topology needs a new family | one family per topology, chosen by the class: its builder, decks, rig and program (large) |
| The class's values are prose, so the limits file is our reading | whoever reads the prose decides what is graded | a `limits` block in each row of PLUGS's class file, which is David's call on PLUGS's format |
| The control board's rules (`gates/`, from `bench/board.json` and `bench/family.json`) and the sensing station name the chip's pins | fair while the board is given; a second control board needs its own | pin roles on the controller's type |
| `circuit_stations/` keeps the reference's filter nets by name (`bench/circuit.json` `nets.filter`) when it trims a deck | a hand-in's own filter nets are judged as the panel's | find the mains side from the circuit, as the Y check now does, and check the reference's figures stay the same |
| A requirement points at a finding by the start of its words | a reworded finding breaks the link | stable finding ids, such as `H11.blade_v` |
