# The chip

A model of the STM32G431 as far as `firmware/` uses it, in Rattle's language but without proofs. It runs the very bytes that would go into the flash: the processor's Thumb instructions, exceptions and priorities, two stacks, the clocks, three timers, both converters, the current's amplifier, the pins and the watchdog.

- **Time** is counted in cycles. Each instruction takes the most that Arm's manual gives, and each new line of flash takes its full wait, as if there were no cache. A real chip is faster.
- **The converters** charge a 5 pF capacitor from the real parts at the pin, with the sampling time that the program chose, and add noise. Each pin follows what drives it through its own resistance and capacitance, to the moment of each reading, and while the converter samples, its capacitor stands on the pin too. Until 20 December 2026 a pin moved once in each 2 µs step of the rig. As the build's clock slid against those steps, the line's reading jumped by 3 or 4 steps, and the chip cut off 14 of 5,000 healthy runs where the code cut off 2. With the pins mended, both cut off 2. With the question's later rule, the chip cuts off 3 and the code 2, all with notches and ringing.
- **Misuse goes on a list**, because a real chip would say nothing: a part used before its clock is on, too few waits for the flash, a converter clocked too fast, two switches of one leg on at once.
- **An instruction or a register that it doesn't know** ends the run as a fail. It doesn't guess.

**It is our own reading of ST's and Arm's documents.** The same hands wrote the model and the firmware, so a fact that we got wrong is wrong in both, and no room sees it. The processor is the better checked half: over hundreds of millions of ticks it gave the same orders as Rattle's own build. Nothing like that covers the clocks, the timers and the converters. A second emulator, and then a real chip on a bench, would.
