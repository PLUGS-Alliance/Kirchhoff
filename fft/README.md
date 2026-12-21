# fft: the discrete Fourier transform, in Rattle

`fft(x)` gives X[k] = Σⱼ x[j] e^(−2πi jk/n) for a list of any length n, with no scaling, as numpy's `fft.fft` does;
`rfft` gives the bins k ≤ n/2 of a real list, as `numpy.fft.rfft`, and `rfftfreq` their frequencies. The circuit
stations (circuit_stations/) read the mains' harmonics and the radio-noise receiver with it. It reads and writes
nothing.

## Method and sources

- J. W. Cooley and J. W. Tukey, "An algorithm for the machine calculation of complex Fourier series", *Mathematics of
  Computation* 19 (1965), 297–301. A length n = p·m, p its least prime factor, is p transforms of length m of the
  samples p apart, joined by the twiddle factors W^(rk). A prime length is summed directly.
- The lengths the Bench uses: 40,000 = 2⁶·5⁴ (the loads' current, half a cycle and its mirror) and 11,111 = 41·271 (the
  receiver's 9 kHz window, CISPR 16-1-1). Neither is a power of two, so the mixed-radix form is the one that fits; a
  prime factor of 271 costs 271 products a bin, which is fast enough here.
- Every twiddle factor comes from one table of the n-th roots of unity. A root e^(−2πi e/n) is taken from the nearest
  quarter turn and the rest of the angle, so that cos and sin only see |angle| ≤ π/4 (`turn`).

## Proved

`src/index.rt` holds the index arithmetic, with contracts that the build proves:

- `root_at(e, n, stride, len)`: the place of W^e in the table, always `< len` when the table has any, and exactly
  `(e mod n)·stride` when n·stride = len.
- `sample_at(start, j, step, len)`: the place of the j-th sample of a sub-transform, always `< len`, and exactly
  `start + j·step` when that is inside.

The rest is checked (memory-safe, no overflow), not proved.

## Tested

- `src/lib.rs`: the transform equals the direct sum for every length from 1 to 123, a cosine lands in its own bin, and
  the bins' frequencies.
- `golden/`: numpy 2.3.3's `rfft` of the reference design's own waveforms, from ngspice's answers: the loads' current
  at full load (40,000 points, 64 bins kept) and one noise window (11,111 points, every bin). Each bin agrees within
  1e-12 of the largest. On the stations' real figures the Rattle and numpy answers came out equal to the last bit
  (circuit_stations/README.md).

```sh
bazel test --disk_cache=$HOME/.cache/kirchhoff-disk-cache //fft:all
```

## Tactical calls

- **Mixed radix, not Bluestein.** Bluestein's chirp would take any length through powers of two, at three transforms
  and more rounding. The two lengths in use factor into small primes or two primes, so the plain recursion is shorter
  and its rounding is closer to numpy's pocketfft, which also works by the least factors.
- **Recursion over a table.** One table of n roots, read with a stride, keeps every twiddle the same number however
  deep the recursion goes; it is what `index.rt` proves inside.

## Not done yet

- The values are not proved: no contract says how close a bin is to the exact transform. The tests and the golden
  files stand for that.
- A large prime length is slow (n² for a prime n). Bluestein would fix that if a station ever needs one.
- No inverse transform; no station uses one.
