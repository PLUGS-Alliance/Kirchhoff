# solver: the Solver port, and its first adapter

The circuit stations (circuit_stations/) write SPICE decks and ask for their answers through one port:

```rust
pub trait Solver {
    /// Solves each named deck, at most `workers` at once; one `Told` for each, in the order asked.
    fn solve(&mut self, decks: &[(String, String)], workers: usize) -> Vec<Told>;
}

pub struct Told { pub name: String, pub answer: Result<Answer, String>, pub said: String }
```

`Answer` holds the columns of a transient run by their names, lowered: `time`, `v(net)` and `i(coil)`, as ngspice
names them. `v(a, b)` and `i(coil)` read them as bench/solve.py's `Answer` did (a node that the answer lacks is an
error, ground is `0`). `from_raw` reads ngspice's binary raw file, and `to_raw` writes one.

A deck with no answer is an `Err` with what the solver said, worded as bench/solve.py worded it ("ngspice gave no
answer: ..."). bench/solve.py and tests/spice.py were retired on 21 December 2026 (`BENCH-IN-RATTLE.md`); this
port is the one way to ngspice.

## The adapters

- `solver:docker` (`docker/lib.rs`): ngspice in KiCad's image (`kicad/kicad:10.0.9-full`), started as tests/spice.py
  started it: `docker run --rm --network none --user UID:GID -e HOME=/tmp -v tests:/code:ro -v FOLDER:/work -w /work
  IMAGE python3 /code/spice_inside.py NAME.cir NAME.raw`, one thread a worker. engine/engine.json's `adapters.solver`
  names the image, the folder and the script.
- `Cached` (same file): any solver behind a cache of answers by the sha256 of the deck's text (`SHA.raw`, `SHA.said`).
  A deck seen before is not solved again. With `may_solve` false a deck that is not in it has no answer, so a rerun
  shows that the decks are the same bytes. The equivalence runs and `$KIRCHHOFF_SPICE_CACHE` use it.

No proof covers the adapters: //run calls the C library's `posix_spawnp`, ngspice is C, and `tests/spice_inside.py`
loads ngspice's library with Python's ctypes inside the image.

## For the Rattle ngspice (`whole-stack`)

The Rattle port of ngspice lands as a second adapter with no change to the stations:

```rust
pub struct Native { /* the solver's own settings */ }

impl solver::Solver for Native {
    fn solve(&mut self, decks: &[(String, String)], workers: usize) -> Vec<Told> {
        // parse each deck, run its `.tran`, and give its vectors as an Answer:
        //   Answer::from_columns(names, columns), with names `time`, `v(node)` and `i(coil)` (or `coil#branch`),
        //   lowered, and the columns on the time points the run took.
    }
}
```

What the decks use, so what it must solve (counted over the 56 decks of the golden test): R, C and L (with `IC=`),
mutual inductance K; independent V sources with PWL; voltage-controlled switches (`S`, `.model ... SW`); diodes
(`.model ... D(IS N RS CJO VJ M TT)`); a transformer's ideal core as a VCVS (`E`) and a CCCS (`F`) on a sensing V
source; behavioural sources (`B ... V=` or `I=`, with `sin`, `exp`, `pow`, `abs`, `sgn`, `min`, `max` and `v(a,b)`);
`.tran STEP STOP 0 STEP uic`, `.save all`, and `.options method=gear maxord=2 reltol abstol vntol chgtol itl4` as
bench/circuit.json's `solver.options` gives them. A station reads only what it names, so an answer may hold more
columns. Where the native solver takes other time points than ngspice, the findings move by its error, not by the port.

Engine wiring: engine/adapters `solver()` picks the adapter for `//engine:grade`; a `Native` adds one arm there.

## Not done yet

- The Docker adapter keeps no `.took` (seconds a deck took), which tests/spice.py's caller wrote; nothing read it.
- `to_raw` writes the binary form only; ngspice's ASCII raw form is not read.
- No timeout on a deck: tests/spice.py had none either.
