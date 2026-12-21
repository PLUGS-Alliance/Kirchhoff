# The processor against Renode

Runs [`cortex/`](../cortex/README.md) and Renode 1.17.1 on the same programs and compares what they leave behind. The cases, the limits, the planted faults and each place where Renode leaves Arm's manual are in [`stations/cortex-renode.json`](../stations/cortex-renode.json).

**It passes on all three chips, run on 21 December 2026.**

| Check | Compared | Equal | Differ only where the referee leaves Arm's manual | Unexplained |
|---|---|---|---|---|
| Which bits are an instruction (LLVM is the referee) | 1,510,172 | 1,508,448 | 1,724 | 0 |
| One instruction from a drawn state | 60,810 | 59,527 | 1,283 | 0 |
| Interrupts: lines that the handlers log | 24,812 | 8,142 | 16,670 | 0 |
| Watchdogs | 10 | 10 | 0 | 0 |

All 115 planted faults are caught on each chip: 104 instructions swapped for another, 9 in the interrupts, 2 in the watchdog's clock.

## Read this before you trust the table

- **Two thirds of the interrupt lines differ from Renode**, always in the same two fields of one register: ISRPENDING and VECTPENDING of the interrupt control and state register. Renode doesn't model the first and gives a narrower second. So Renode says nothing about those two fields. All the other words of those lines are equal.
- **"Leaves Arm's manual" is our judgement**, held against the manual itself (DDI 0403E.e) on 21 December 2026. The faults in Renode's side-by-side sums stand on arithmetic alone: we worked out 574 such sums a second way, ours was right in all of them, and Renode was wrong in six kinds.
- **Departures were added after the first comparison**, each with its evidence. No limit was widened. The instruction check was made harder along the way: from 6,000 tests to 20,000 on each chip, and from 10 of each kind to 40.
- **Some tests are not drawn,** because Renode can't answer them: jumps to even addresses, unaligned faults, and some writes without privilege. The tests in `cortex/src/tests.rs` hold those. `wfi`, `wfe` and `bkpt` are not drawn either, and nothing holds them.
- **Left out of the first row:** 259,681 encodings of coprocessors and 289,539 that the decoder calls unpredictable.
- Three seeds that had not been used before, 101 to 103, gave 60,315 more instructions with nothing unexplained.

## What it found in our own code

- The watchdog bit at once when a program wrote its window register. Writing it only restarts the count.
- Before its first feed the watchdog counted from the reload value. ST's counts from 0xFFF. Reading Renode's source showed this one.

## How it works

1. `cortexcheck` draws the programs from the station's seed. LLVM, inside the pinned Rust toolchain, assembles them, so our reading of an instruction isn't checked against itself.
2. It writes Renode's platform from the chip's file. Renode runs outside and is never linked.
3. Rattle runs the same bytes on `cortex` and compares registers, flags, stacks, masks, fault registers and memory. A run that didn't write all its records is refused, because two empty records would be equal.

```
bazel build //cortexcheck
mkdir -p OUT/instructions-stm32g431kb
bazel-bin/cortexcheck/cortexcheck run stations/cortex-renode.json instructions stm32g431kb OUT RENODE
bazel-bin/cortexcheck/cortexcheck planted stations/cortex-renode.json instructions stm32g431kb OUT
```

The checks are `encodings`, `instructions`, `exceptions` and `watchdog`. `encodings` doesn't use Renode; give it any word in that place. `judge` compares again without running Renode, and `planted` needs a finished `run`. The exit code is 0 for a pass, 1 for a fail, and 2 when it couldn't judge.

`bazel test //cortex:cortex_test` runs the 14 tests of the processor itself.
