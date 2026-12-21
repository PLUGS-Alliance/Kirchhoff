# draw: the Draw port

One random-number generator for every stage of the Bench, in Rattle, the same as `stages/draw.py` in Python. It is the
**Draw** port of `DATA-MODEL.md`: a stage asks it for numbers from a seed and a salt, and holds no generator of its own.
Stages 1 to 10 (`lifecycle/`, `place/`) and the class specification (`classspec/`) draw from it. `stages/draw.py` stays
only while the grading group's Python (`bench/classspec.py`, `bench/scorecard.py`, `bench/faults/faults.py`) draws from it;
the stages' own Python was retired on 21 December 2026.

## What it computes

| Part | File | What it is | Source |
| --- | --- | --- | --- |
| Seeding | `src/words.rt` | SplitMix64: the state steps by the golden gamma 0x9E3779B97F4A7C15, and each state is mixed by `z = (z ^ z>>30) * 0xBF58476D1CE4E5B9; z = (z ^ z>>27) * 0x94D049BB133111EB; z ^ z>>31`. Four words seed xoshiro. | G. Steele, D. Lea, C. Flood, "Fast splittable pseudorandom number generators", OOPSLA 2014; Vigna's `splitmix64.c` |
| The generator | `src/words.rt` | xoshiro256\*\*: output `rotl(s1 * 5, 7) * 9`; step `t = s1 << 17; s2 ^= s0; s3 ^= s1; s1 ^= s2; s0 ^= s3; s2 ^= t; s3 = rotl(s3, 45)`. Period 2^256 - 1. | D. Blackman, S. Vigna, "Scrambled linear pseudorandom number generators", ACM TOMS 47(4), 2021; `xoshiro256starstar.c` |
| Salt | `src/words.rt` | A stream named by a salt starts from the seed word FNV-1a 64 of the UTF-8 bytes of `"{seed}:{salt}"` (offset 0xCBF29CE484222325, prime 0x100000001B3). | Fowler, Noll, Vo, Eastlake, "The FNV non-cryptographic hash algorithm", IETF draft |
| Uniform | `src/stream.rs` | `random() = (x >> 11) * 2^-53`, in [0, 1). `open() = ((x >> 12) * 2 + 1) * 2^-53`, in (0, 1), for the normal. `uniform(a, b) = a + (b - a) * random()`. | Vigna, "Generating uniform doubles in the unit interval", prng.di.unimi.it |
| Bounded integer | `src/stream.rs` | `below(n)`: Lemire's multiply and reject, with no bias. `integers(lo, hi) = lo + below(hi - lo)`; `choice(k) = below(k)`. | D. Lemire, "Fast random integer generation in an interval", ACM TOMACS 29(1), 2019 |
| Normal | `src/normal.rs` | `standard_normal() = ndtri(open())`: one word per normal, by the inverse of the normal distribution function, AS 241 (PPND16), in the order of CPython's `statistics.NormalDist.inv_cdf`. `normal(mu, sigma) = mu + sigma * z`. | M. J. Wichura, "Algorithm AS 241: the percentage points of the normal distribution", Applied Statistics 37(3), 1988, 477-484 |

One word gives one double, one normal or one try at a bounded integer, so the order of draws is plain: a stage that
asks for n uniforms, then n normals, takes 2n words in that order. Nothing is cached between calls (no Box-Muller
pair, no ziggurat table), so the Python and the Rattle stay in step by construction.

AS 241 is good to about 1e-16 relative over (0, 1). It reads one `ln` in its tails. The Rattle uses `ln_nearest`, which
is correctly rounded; CPython uses the C library's `log` (glibc), which is within one unit in the last place and nearly
always the same. Where they differ, a normal moves in its last bit, inside the 1e-15 the tests allow. `sqrt` is
correctly rounded in both.

## How it is checked

- `src/words.rt` carries contracts: each function computes its specification in `specs/Lib.antt`, written over whole
  numbers (a word is a number under 2^64, and `rotl`, `xor`, the shifts and the products are defined there from
  arithmetic). Building the crate proves them: `rotl`, `splitmix_state`, `splitmix_mix`, `seeded`, `scramble`,
  `advance`, `fnv_step` and `fnv1a`.
- `src/tests.rs` holds golden values that `python3 stages/draw.py` printed: the SplitMix64 state and words of seed 7,
  the 1000th word, the salted stream `Draw(7, 'house')`, FNV-1a of `7:house` and of `8:Québec` (UTF-8), four normals,
  `below` for n = 1, 3, 10 and 1000, a mixed stream of every call, and AS 241 at 2^-53, 0.5, 0.75 and other points. The
  words must be equal bit for bit; the doubles within 1e-15 relative.
- `python3 stages/draw.py` runs its own self-test and prints the same golden JSON.

## Not done yet

1. **The specification itself is read, not proved against the C.** The build proves that `words.rt` computes
   `specs/Lib.antt` (the theorem of `//draw:draw` checked on 20 December 2026, with the loop invariant of `fnv1a` in
   `proofs/Invariants.antt`). That the specification is xoshiro256\*\* and SplitMix64 as their authors wrote them rests on
   reading it beside `xoshiro256starstar.c` and `splitmix64.c`, and on the golden words, which match the Python port.
   A test against the authors' own C output (their published first words for a known state) would close that.
2. **A proof about the floating half.** `random`, `open`, `uniform` and `ndtri` are tested, not proved. What to prove:
   that `random()` is `(x >> 11) / 2^53` exactly (the conversion of a 53-bit integer to a double is exact), that
   `open()` is never 0 or 1, and that `below(n) < n` with each value taken by exactly `floor(2^64 / n)` or
   `ceil(2^64 / n)` words (Lemire's lemma 4.1).
3. **AS 241 against a reference.** It is tested at a few quantiles and against CPython. A test against a correctly
   rounded inverse (MPFR's, or a table to 30 digits) over a grid in (0, 1) would show its true error, and should be held
   as golden numbers here.
4. **Jumps.** xoshiro256\*\*'s `jump()` (2^128 steps) would give each stage a stream without hashing a salt. The salt
   works and is simpler to read; a jump would be needed only if two salts' streams had to be proved apart.
5. **Statistical tests.** The generator's quality rests on the paper (it passes BigCrush and PractRand). A run of
   PractRand on the Rattle's output would show the port carries it.
