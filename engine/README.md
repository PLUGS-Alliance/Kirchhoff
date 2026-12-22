# engine/: the Bench's grading engine, in Rattle

One engine: `grade(design, specification, profile) -> stamped result`. It took the place of `bench/grade.py`,
`bench/score.py`, `bench/mcp.py` and the stamp in `stages/common.py` on 21 December 2026, and writes what they wrote.

    bazel build //engine:grade //engine:score //engine:mcp
    bazel-bin/engine/grade --list
    bazel-bin/engine/grade DESIGN OUT [--profile NAME] [--reference SCORE.json] [--stations a,b] [--twin PATH] [--workers N] [--strict]
    bazel-bin/engine/score HAND_IN OUT [--reference SCORE.json] [--twin PATH] [--workers N]
    bazel-bin/engine/mcp          # the five MCP tools, JSON-RPC on standard input and output

`score` is `bench/score.py`'s command line: a hand-in's grade under the default profile, with `OUT/score.json` holding
the keys that score.py wrote, and no `grade.json`. It prints what score.py printed, its last line included (the
score, index, completeness, progress, figures and seconds), with the version of the Bench before them. `//ask` runs it for each answer.
    bazel test //engine:test

A design is a hand-in (a few parts and the control numbers) or a whole device file (it has `types` and `nets`). A
device file runs the twin's stations. A hand-in is built by the family's builder, composed with the profile, judged by
its stations and scored beside the reference. Either way the result goes to `OUT/grade.json`, with a stamp.

## The pattern: ports and adapters

This is A. Cockburn's ports and adapters ("hexagonal architecture", 2005). The core asks the world for what it needs
through a few traits, the ports, and adapters plug the world in. The core reads no file, starts no program and keeps
no limit of its own. A new device, test, utility or simulator is a new file or a new adapter, not a change to the core.

| Port (`src/ports.rs`) | What it gives the core | Adapter today |
|---|---|---|
| `Store` | input files (each recorded with its sha256), sets of files to hash, outputs | `adapters/lib.rs` `Disk`; `src/tests.rs` `World` in memory |
| `Specification` | a limit by key under a profile, the class's rows, the profiles, compose | `src/pinned.rs` over spec/'s core, loaded by spec_pinned |
| `Programs` | start a program, with its exit code and what it said | `Disk`, through //run (posix_spawnp) |
| `Builder` | a device file from a hand-in, or the faults that stop it | `src/builder.rs` over family/ |
| `Clock`, `Tell` | seconds, and a log line | `Disk` |
| `Solver` | SPICE decks to their answers (solver/'s port) | `adapters/lib.rs` `Ngspice`: ngspice in Docker (//solver:docker), or with `$KIRCHHOFF_SPICE_CACHE` set, behind a cache by each deck's sha256 |
| `Draw` | random draws | draw/'s trait; no part of a grade draws yet |

The stations are adapters too (`src/stations.rs`), named in the class file (`classes/CLASS.json`, `stations`; classes/README.md):

- `twin`: starts the twin's program on the composed device file and reads `OUT/findings-<station>.json`.
- `gates`: gates/ in this process, for the completeness and the ratings check.
- `circuit`: circuit_stations/ in this process, once a grade, for the stage, loads, surge, closing, weld, sensing,
  unplugged, noise and heat stations. Its limits come through the `Specification` port under the run's profile, its decks
  go to the `Solver` port, and its facts are the class's files (`files` in its class file).
- `trip`: the twin's `trip-quick` station on the composed device, told the relay's and the varistor's figures as
  bench/score.py tells them (`told_to_the_twin`), judged in Rattle. The words and keys it reads are `adapters.trip`'s.

The facts are in the class file and in `engine.json`, never in the code. The class file holds what belongs to one class of
device, and `engine.json` what is the same for every class: the adapters' programs and
answer files, the score's directions, clamp, floor and digits, the bill's prices for plain parts, the stamp's grader
list, and which crates are proved. Code holds methods, files hold facts (DATA-MODEL.md).

## The stamp

The stamp has the same fields as `stages/common.py`'s had, in the same order (`specification`, `specification_files`,
`limits`, `tests`, `bench`, `pool`, `weights`, `id`), with the profile, as `bench/grade.py` wrote it. It adds two:

- `inputs`: every file that the engine read, by its path and its sha256 at the time it was read.
- `proved`: each crate that graded this kind of design, and how far it is proved: `proved`, `checked` (Rattle's
  safety checks, no contracts) or `not proved`, with why. The claim is checked: a crate said to be proved or checked
  must not have `proved = False` in its Bazel rule, and that BUILD file becomes an input.

The id is the first 12 hex digits of the sha256 of every other field, written as Python's
`json.dumps(sort_keys=True)`. Because it covers `inputs` and `proved` as well, it is not Python's id.

`src/seal.rt` holds the two checks of every stamp, proved: a sealed stamp names each field that a stamp must have,
with a value that is not empty (`Complete`), and it names each file that was read, with the hash it had (`NamesAll`).
`Sealed` has private fields and is made only by `Sealed::seal`, and a result is written only with a `Sealed`. So a
result whose stamp is incomplete, or leaves out a file the engine read, is refused, and nothing is written.

## What equals the Python

Checked on 20 December 2026, against `bench/grade.py` at this commit's parent tree, with the twin of the whole-bench
worktree:

| Design | Profile | grade.json |
|---|---|---|
| `devices/micro-inverter.json` with its `rules` removed | bc-hydro (the only profile) | equal |
| `bench/reference.json` | bc-hydro | equal |

"Equal" means: both files parsed, the same keys in the same order, every number within 1e-9 of the other's (relative),
the same type of number (an integer stays an integer), and the stamp's fields about the inputs the same
(`specification`, `specification_files`, `limits`, `tests`, `bench`, `pool`, `weights`). The `seconds` differ by run and
are left out, and so is the stamp's `id` (above). The composed `OUT/device.json` is the same, byte for byte. `--list`
prints the same lines. The MCP server answers the same session of eight messages (initialize, a notification,
tools/list, specification, limits, stations, compose, an unknown tool, an unknown profile) with the same JSON, and its
composed file is the same, byte for byte. The scripts that ran the Python side are kept outside the repository.

Checked again on 21 December 2026, on the tree merged with whole-bench, before the Python went (BENCH-IN-RATTLE.md,
"Grading and tools: retired"): a device grade (grade.json equal but the seconds and the stamp; the 21 other files byte for
byte), the reference hand-in (grade.json and score.json equal but the seconds and the stamp; the printout the same but
the seconds), `//engine:score` against score.py on the reference and on a hand-in that can't be built (score.json byte
for byte with the stamp swapped, and the seconds masked), and a session of ten MCP messages (byte for byte, with the
output folder's path masked).

The tests in `src/tests.rs` run the core on ports held in memory: a device grade with a station that did not run, the
stamp naming every input by its sha256, a changed input changing the stamp, a claim of proof that its rule denies, a
hand-in that cannot be built, an unknown profile, and the seal's refusals.

## What is proved

- `//engine:engine`: checked (memory-safe, no overflow) in the Rust dialect, and `src/seal.rt` proved: the stamp's
  two checks mean `Complete` and `NamesAll` (specs/Lib.antt).
- The crates it uses keep their own proofs: gates/ (the score's decision), spec/'s core (which figure a limit is),
  sha256/ (the word functions and a round of FIPS 180-4), family/ (holds and apart).
- Not proved: `//engine:adapters`, `//engine:grade`, `//engine:score` and `//engine:mcp`. They read files and start programs through
  //run and spec_pinned, which call the C library, so their rules have `proved = False`.

## Tactical calls, and why

1. **The core is in the Rust dialect, with the seal in plain Rattle.** json/, spec/'s core and family/ have `.rs` roots,
   and a confined (plain Rattle) crate can't call an unconfined one. So the core can't be confined yet; its checks
   that need contracts sit in `seal.rt`, which takes only lists of strings.
2. **MCP is a new binary, `//engine:mcp`, not tools in server/.** server/ is a session over one board's log, started
   with that log, and is proved safe. The engine is stateless and starts programs through //run, which no proof
   covers. Its JSON-RPC loop is server/'s, copied.
3. **The circuit stations run in this process,** through circuit_stations/ (its README says how they equal the Python's).
   The engine passes the composed device file, the profile's limits and its own Solver; it reads the weighted
   efficiency from the loads station's figures and the temperatures from the heat estimate, as score.py's judge gave
   them. The trip station is the engine's: the twin runs it, so it needs the twin and not the circuit crate.
4. **The stamp's `id` covers every other field,** `inputs` and `proved` too, so the id answers for everything the
   stamp says. It is therefore not Python's id, and the comparison leaves it out.
5. **`score.json` carries the same stamp as `grade.json`.** Python's `score.json` has `common.stamp()` without the
   profile; one stamp for both files is simpler and says more.
6. **A function's weight is written as `bench/functions.json` writes it** (3, not 3.0), as Python keeps it. gates/
   holds it as a number; the engine maps each value back to its text, and refuses a table that writes one value two
   ways.
7. **The limits file is the Specification port's alone.** The disk adapter reads it once for the port (so the stamp
   names it), checks its hash against the name spec/ gives it, then refuses any other read of it: through `input`,
   `hashed` or `output`. The core reads a limit only through `Specification::limit`.
8. **A proof claim is checked against its Bazel rule,** so `engine.json` can't say a crate is proved while its rule
   says `proved = False`.
9. **The disk adapter's patterns take one star, in the last part of the path,** which is what the grader list needs.
   Any other pattern is refused rather than read wrongly.
10. **Paths the user gives** are read against the folder `bazel run` was started in (`BUILD_WORKING_DIRECTORY`), or the
    working folder; a file under the repository is named in the stamp by its path from the root.
11. **Device stations run one after another,** as `bench/grade.py` runs them.
12. **The bill reads masses in g and kg only,** the units the catalogue uses; another unit is refused.

## Not done yet

- **ngspice in Rattle.** The circuit stations are Rattle, but ngspice is C, started in Docker, and read through
  `tests/spice_inside.py` (Python with ctypes, inside the image). The Rattle ngspice (branch `whole-stack`) plugs in as a
  second `Solver` adapter in `adapters/lib.rs`; solver/README.md gives the shape it needs.
- **A confined core.** When json/ (and spec/'s core, family/ and gates/) have plain Rattle roots (`mod all; pub use
  all::*;` with the body in the Rust dialect), the core can be confined, and "no IO except through the ports" proved
  by confinement rather than kept by review.
- **The step from the stamp's JSON to the seal's lists** (`stamp::seal`) is checked, not proved.
- **The twin in process.** twin/ is a binary; the engine starts it as a program. An in-process adapter needs twin/ to
  offer a library.
- **Only one profile exists** (bc-hydro), so "each profile" was one run. A second profile needs no code.
- **The log is not Python's, line for line.** The engine tells the completeness, then each station in the order of
  `engine.json`'s stations, as score.py's judge told them, with the ratings check after the stage. grade.json is the
  same; Python's judge told the completeness twice and its stations before the ratings check. Since 21 December 2026
  each circuit station's line ends with its seconds, and a hand-in's grade ends with score.py's last line, so a
  hand-in's printout is score.py's but the seconds.
