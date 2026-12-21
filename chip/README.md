# The chip

A model of the STM32G431 as far as `firmware/` uses it, in Rattle's language but without proofs. It runs the very bytes that would go into the flash: the processor's Thumb instructions, exceptions and priorities, two stacks, the clocks, three timers, both converters, the current's amplifier, the pins and the watchdog, and the one-time area with the flash's program step.

- **Time** is counted in cycles. Each instruction takes the most that Arm's manual gives, and each new line of flash takes its full wait, as if there were no cache. A real chip is faster.
- **The converters** charge a 5 pF capacitor from the real parts at the pin, with the sampling time that the program chose, and add noise.
- **Misuse goes on a list**, because a real chip would say nothing: a part used before its clock is on, too few waits for the flash, a converter clocked too fast, two switches of one leg on at once.
- **An instruction or a register that it doesn't know** ends the run as a fail. It doesn't guess.
- **The one-time area** is 1 KB at 0x1FFF_7000. The program step writes it a double word at a time, after the two keys. A double word that isn't blank takes only zeros; anything else is a programming error and changes nothing. A debugger can do the same only below level 2 of the read-out protection. All of this is from memory of RM0440, which we didn't read.
- **A wire at a pin** holds it high or low through every reset, as a link at a header would. A pin with no driver and no wire reads its pull.

**It is our own reading of ST's and Arm's documents.** The same hands wrote the model and the firmware, so a fact that we got wrong is wrong in both, and no room sees it. The processor is the better checked half: over hundreds of millions of ticks it gave the same orders as Rattle's own build. Nothing like that covers the clocks, the timers and the converters. A second emulator, and then a real chip on a bench, would.
