# scale: how to cut a feeder's run

A trial for the brief "design how Bench simulations run at scale", 21 December 2026. It runs one made feeder of 1,024 homes, second by second, cut five ways on four machines, and compares speed and bits.

**One feeder is one piece. Do not split it across machines. Put many feeders side by side instead, and use a GPU when the home's model is light enough.** All cuts on all machines gave the same bits, because everything that crosses between a home and the feeder is a whole number.

## What was measured

An i9-13900H laptop with 20 threads and an RTX 3050 with 4 GB, on 21 December 2026. Other sessions held the load average between 62 and 110, so wall times are high and noisy. CPU seconds are the figure to plan with. Each row is the least of two runs, or one run for the windows, or the middle of five where it says so. All K, on this machine, for this made home. The work of the shorter runs is set against one thread's 40 CPU ns in the same dark hours.

| Cut | Simulated | CPU ns a home-second | Wall ns a home-second | Against one thread |
| --- | --- | --- | --- | --- |
| One feeder, one thread | 13 h | 43 | 78 | 1 |
| One feeder, voltages by the whole matrix | 2 h | 66 | 119 | 1.6 times the work |
| One feeder in step, 2 threads | 30 min | 55 | 241 | slower on the clock |
| One feeder in step, 16 threads | 30 min | 115 | 638 | 2.9 times the work, slower on the clock |
| One feeder by windows of 600 s, 8 threads | 6.5 h | 210 | 120 | 5 times the work, 4.2 rounds a window |
| The same on lines ten times as long | 6.5 h | 588 | 617 | 15 times the work, 11 rounds a window |
| 16 feeders, 16 threads | 6.5 h | 44 | 25 | the same work |
| GPU, 1 feeder | 13 h | | 8.5 | |
| GPU, 64 feeders | 24 h, five runs | | 0.45, from 0.39 to 0.65 | 95 times one core |
| GPU, 64 feeders, whole matrix | 13 h | | 0.87 | 49 times one core |
| WebAssembly under Node, one thread | 13 h | 48 | 69 | 1.1 times the work |
| WebAssembly, 16 feeders, 16 threads | 13 h | 47 | 27 | 1.1 times the work |

`python3 scale/run.py time OUT` writes them to `times.json`. The run behind this table is in [`times.json`](times.json).

## The bits

`python3 scale/run.py check OUT` makes 26 comparisons of digests and one check of the heat law. All 27 pass.

- For the feeder on usual lines and on lines ten times as long: one thread twice, the matrix, 4 threads in step, windows of 60 s and of 600 s, WebAssembly under Node, and the GPU by walk and by matrix. Each has the digest of one thread. 16 feeders on 5 threads, on the GPU and in WebAssembly agree feeder by feeder.
- The digest covers every transformer's voltage at every second and every number of every home at the end.
- The planted fault, one home's load changed by one part in 1,024, changes the digest. Planting 2^-24 of a degree in a thermostat did not: no thermostat switched in another second, so the run really was the same.
- The control in floating point fails as it should. The matrix gives other bits than the walk. The GPU gives other bits than the CPU with nvcc's own settings, and the same bits only with `--fmad=false` and every sum in one fixed order.
- The same WebAssembly piece ran in the Workers runtime on this machine (`workerd`): the same digest, 8 MB of WebAssembly memory for 16 feeders' data, 83 MB for the whole process. A real Worker allows 128 MB.
- 64 feeders for a whole day gave the digest `fa49e09cb3fec4b6` on 12 threads in 53 s and on the GPU in 2.2 to 3.7 s.
- The whole-number house strays 0.00006 K in a day from `home`'s own solution of the same two temperatures.

## Tactical calls

1. **Whole numbers for state and for what crosses.** Temperatures in 2^-24 °C, voltages in 2^-20 of nominal, watts, joules. A sum is then the same in any order. Voltages stay in 2^-44 until a home reads one, so the walk and the matrix round once, in the same place.
2. **A home reads the voltage of the second before.** That makes a second's work independent between homes, and makes the windows converge to the same bits as running in step.
3. **Real numbers only at set-up.** `trial/src/setup.rs` turns the facts into a case file once. No runner calls `exp`, so none has to agree with another on it. The house's one-second law comes from `home::etp`.
4. **Inverters move towards their aim over about 5 s.** Without that, and with lines far too weak, inverters that answered one another a second late swung for ever and the windows did not converge. The first version had both mistakes.
5. **Draws are a hash of (home, minute).** Any machine makes any draw, and a home's figures do not depend on how many homes there are.
6. **CUDA C for the GPU, and `rustc` for WebAssembly.** Rattle has neither target. WebAssembly is built from the same files that Rattle compiles. The GPU's home is written a second time in `gpu/feeder.cu`, and the digests hold the two together.
7. **63 registers a GPU thread.** With more, a block of 1,024 threads does not launch.

## What it does not show

- The feeder and the homes are made (`made.json`, nearly all marked `?`). Do not quote its voltages, trips or energy as findings.
- The home is light: 16 numbers. The real connected house will be heavier, by a factor nobody has measured, and may suit a GPU less.
- The linear method has no losses and no unbalance between phases. Slices 5 to 7 of `STACK.md` bring those.
- Nothing ran on Cloudflare or on any rented machine.

## Files

| File | What it holds |
| --- | --- |
| `made.json` | the made feeder's facts, each with its unit, mark and source |
| `feeder/` | one home for a second, the feeder's voltages, the window cut, the control in floating point |
| `trial/` | the set-up, the thread cuts and the command line |
| `gpu/feeder.cu` | the same home and feeder for a GPU |
| `wasm/` | the piece, a runner for Node, a Worker and its local configuration |
| `run.py` | builds, checks and times |

```
bazel build //scale/trial
python3 scale/run.py build /tmp/scale
python3 scale/run.py check /tmp/scale one     # and one-long, and float
python3 scale/run.py time /tmp/scale
```
