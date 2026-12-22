@ Carries out a table of small jobs on the parts around the processor: store a word, load one and write down some of its
@ bits, wait until a register shows a value and write down how long that took. The checker draws the table and knows
@ what each word of the log is. No interrupt is taken: the program looks at the pending bits instead.
@
@ The checker writes the names in capitals before this text, from the chip's file. The table comes after it.

.syntax unified
.thumb

vectors:
    .word MAIN_STACK
    .word reset - vectors + CODE + 1
    .rept 14 + INTERRUPTS
    .word stuck - vectors + CODE + 1
    .endr

.macro put reg, value
    movw \reg, #((\value) & 0xffff)
    movt \reg, #((\value) >> 16)
.endm

.equ PATIENCE, 60000            @ turns of the loop that waits

reset:
    put r8, VARIABLES
    put r7, RECORDS
    put r11, TABLE
    put r6, 0xE000E010
    @ The tick timer counts the processor's clocks down, over and over, from 24 ones.
    mvn r0, #0xFF000000
    str r0, [r6, #4]
    str r0, [r6, #8]
    movs r0, #5
    str r0, [r6]
    ldr r5, [r6, #8]

@ A job is four words: which, where, and two values. Job 0 is the last.
next:
    str r7, [r8]
    ldmia r11!, {r0, r1, r2, r3}
    cbz r0, finished
    cmp r0, #1
    beq store
    cmp r0, #2
    beq store_half
    cmp r0, #3
    beq load
    cmp r0, #4
    beq mark
    cmp r0, #5
    beq delay
    cmp r0, #7
    bls wait
    b stuck

finished:
    put r0, 0x600DF00D
    str r0, [r8, #12]
    b .

store:
    str r2, [r1]
    b next

store_half:
    strh r2, [r1]
    b next

load:
    ldr r4, [r1]
    ands r4, r4, r2
    str r4, [r7], #4
    b next

mark:
    ldr r5, [r6, #8]
    b next

delay:
    ldr r4, [r6, #8]
    subs r4, r5, r4
    bic r4, r4, #0xFF000000
    cmp r4, r2
    blo delay
    b next

@ 6 writes down the clocks since the mark, and 7 only waits.
wait:
    put r9, PATIENCE
1:  ldr r4, [r1]
    ands r4, r4, r2
    cmp r4, r3
    beq 2f
    subs r9, r9, #1
    bne 1b
    mvn r4, #0
    b 3f
2:  ldr r4, [r6, #8]
    subs r4, r5, r4
    bic r4, r4, #0xFF000000
3:  cmp r0, #6
    bne next
    str r4, [r7], #4
    b next

stuck:
    put r0, 0x0BAD0BAD
    str r0, [r8, #12]
    b .
