# sha256

SHA-256 in Rattle's Rust dialect, for the pin of the class specification (a file is named by its sha256, and a file
with another one is refused) and for a score's stamp, which names each file it rests on by its hash.

`digest(bytes) -> [u8; 32]`, `hex(bytes) -> String` (64 lowercase digits, as `sha256sum` writes them), `to_hex`.

## The standard

NIST FIPS 180-4, *Secure Hash Standard*, August 2015. The code follows it section by section:

| Section | What | Here |
| --- | --- | --- |
| 4.1.2 | Ch, Maj, Σ0, Σ1, σ0, σ1 on 32-bit words | `words.rt`: `choose`, `majority`, `big_sigma0`, `big_sigma1`, `small_sigma0`, `small_sigma1` |
| 4.2.2 | the 64 constants K | `K` |
| 5.1.1 | padding: a 1 bit, zeros, the length in bits as 64 bits, to a multiple of 512 | `digest`, the tail |
| 5.3.3 | the initial hash value | `H0` |
| 6.2.2 | a word of the message schedule, a round | `words.rt`: `next_word`, `round` |
| 6.2.2 | the whole schedule, the 64 rounds, the sum | `compress` |

All arithmetic is modulo 2^32 (`wrapping_add`), as section 3.2 says. The message is whole bytes; FIPS 180-4 allows any
number of bits, and the Bench never hashes a part of a byte.

## How it is checked

`bazel test //sha256:sha256_test` runs the two examples of NIST's published example values for SHA-256 ("abc", one
block; the 448-bit message, two blocks), the empty message, the 896-bit message and a million `a`, and lengths 55, 56
and 64, where the padding takes one block or two. Each expected digest was checked against Python's `hashlib` and
`sha256sum`. The equivalence run also compares this digest with `sha256sum` on PLUGS's pinned class file and on the
limits file.

## What is proved

`specs/Lib.antt` writes sections 3.2, 4.1.2 and 6.2.2 in AnTT, on numbers below 2^32, after the four-round
specification in Rattle's own repository (`logic/semantics/denotation/src/Sha256.antt`), with T1's sum written left to
right as the standard writes it. ROTR is the core library's `rotate_right 32`.

`words.rt` is proved equal to it, for every input: the six functions of 4.1.2, a word W_t of the schedule from
W_{t-2}, W_{t-7}, W_{t-15} and W_{t-16}, and one round on the eight working variables with K_t and W_t. The build checks
these each time (`bazel test //sha256:sha256_test`). The rest of the crate is proved safe only: no overflow, every
index in bounds.

## Not done yet

1. **`compress` proved.** Its contract, its loops' invariants and the specification of the whole of 6.2.2 (`schedule`,
   `rounds`, `add_states`, `compress` in `specs/Lib.antt`) are written. With them the first loop proves, and three
   goals stay open; `draft/README.md` says which and what each needs: a short proof by hand that reads a word of the
   standard's schedule as the element the code reads.
2. **`digest` proved**: the padding of 5.1.1 as a function on the message's bytes, and the loop over the blocks as a
   fold of `compress` from H0. Then `hex` against the digest's bytes.
3. **K and H0 against 4.2.2 and 5.3.3.** The constants are copied from the standard; the test vectors would fail on
   almost any slip, but a proof would check each against the cube and square roots of the primes, or at least against
   a second copy in the specification.
4. **The test vectors as theorems.** Once `digest` is proved, `specs.sha256 "abc" ≡ ...` can be checked by evaluation
   in AnTT, if 64 rounds fit in its step limit.
