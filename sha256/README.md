# sha256

SHA-256 in Rattle's Rust dialect, for the pin of the class specification (a file is named by its sha256, and a file
with another one is refused) and for a score's stamp, which names each file it rests on by its hash.

`digest(bytes) -> [u8; 32]`, `hex(bytes) -> String` (64 lowercase digits, as `sha256sum` writes them), `to_hex`.

## The standard

NIST FIPS 180-4, *Secure Hash Standard*, August 2015. The code follows it section by section:

| Section | What | Here |
| --- | --- | --- |
| 4.1.2 | Ch, Maj, Σ0, Σ1, σ0, σ1 on 32-bit words | `choose`, `majority`, `big_sigma0`, `big_sigma1`, `small_sigma0`, `small_sigma1` |
| 4.2.2 | the 64 constants K | `K` |
| 5.1.1 | padding: a 1 bit, zeros, the length in bits as 64 bits, to a multiple of 512 | `digest`, the tail |
| 5.3.3 | the initial hash value | `H0` |
| 6.2.2 | the message schedule and the 64 rounds | `compress` |

All arithmetic is modulo 2^32 (`wrapping_add`), as section 3.2 says. The message is whole bytes; FIPS 180-4 allows any
number of bits, and the Bench never hashes a part of a byte.

## How it is checked

`bazel test //sha256:sha256_test` runs the two examples of NIST's published example values for SHA-256 ("abc", one
block; the 448-bit message, two blocks), the empty message, the 896-bit message and a million `a`, and lengths 55, 56
and 64, where the padding takes one block or two. Each expected digest was checked against Python's `hashlib` and
`sha256sum`. The equivalence run also compares this digest with `sha256sum` on PLUGS's pinned class file and on the
limits file.

## Not done yet

1. **A proof against a functional specification.** The build proves the crate safe (no overflow, every index in
   bounds), not that it computes SHA-256. The next step: write FIPS 180-4 as an AnTT function over lists of bits or
   32-bit words (`specs/Sha256.antt`), move `compress` and `digest` to `.rt` with `ensures { result ≡ specs.sha256
   message.now }`, and prove the loops by invariants (the schedule's first `t` words; the state after `t` rounds). The
   word operations need `native.Bits`' `bit_laws` for rotation as `x / 2^n + x * 2^(32-n) % 2^32`.
2. **The test vectors as theorems.** Once the specification exists, `specs.sha256 "abc" ≡ ...` can be checked by
   evaluation in AnTT, if 64 rounds fit in its step limit.
