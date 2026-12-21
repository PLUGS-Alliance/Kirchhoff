@ Runs one instruction at a time, each from a state that a table gives, and records the whole state after it.
@
@ The checker writes the names in capitals before this text, from the chip's file. After it come the table, with 22
@ words for each test, and the slots that hold the instructions. Every slot is full of `svc 0` around its
@ instruction, so whatever the instruction does, the next thing to happen is an exception. The one handler here takes
@ them all: it records, and it makes a new frame from which the next test starts.

.syntax unified
.thumb

vectors:
    .word MAIN_STACK
    .word reset - vectors + CODE + 1
    .rept 14 + INTERRUPTS
    .word handler - vectors + CODE + 1
    .endr

.macro put reg, value
    movw \reg, #((\value) & 0xffff)
    movt \reg, #((\value) >> 16)
.endm

reset:
    put r0, VARIABLES
    @ The memory starts empty. If a test is already counted, some test jumped back here: say so, and stop.
    ldr r1, [r0, #8]
    cbz r1, 1f
    put r1, 0x0BAD0BAD
    str r1, [r0, #12]
    b .
1:
    put r1, RECORDS
    put r2, TABLE
    movs r3, #0
    stmia r0, {r1, r2, r3}
    movs r4, #0
    movs r5, #0
    movs r6, #0
    movs r7, #0
    mov r8, r3
    mov r9, r3
    mov r10, r3
    mov r11, r3
    mov r12, r3
    mov lr, r3
    msr apsr_nzcvqg, r3
    movs r0, #0
    movs r1, #0
    movs r2, #0
    svc 0
    b .

handler:
    @ The four greater-or-equal flags, as bytes of r12. An exception doesn't change them. They are read with an
    @ instruction that uses them, because Renode leaves them out of the status that it saves.
    mov.w r1, #-1
    movs r2, #0
    sel r12, r1, r2
    tst lr, #4
    ite eq
    mrseq r0, msp
    mrsne r0, psp
    put r1, VARIABLES
    ldr r2, [r1]
    mrs r3, ipsr
    stmia r2!, {r3, lr}
    str r0, [r2], #4
    stmia r2!, {r4-r11}
    @ Two things are not asked, because Renode gets them wrong every time: the four flags in the saved status, which
    @ it leaves out, and the choice of stack in the control register, which a chip clears for a handler. The tests of
    @ the crate cortex hold both. The frame may lie in the scratch memory, so it is cleared there as well.
    ldmia r0!, {r4-r11}
    bic r11, r11, #0xF0000
    str r11, [r0, #-4]
    stmia r2!, {r4-r11}
    mrs r3, msp
    mrs r4, psp
    mrs r5, control
    bic r5, r5, #2
    mrs r6, primask
    mrs r7, basepri
    stmia r2!, {r3-r7}
    put r8, 0xE000ED28
    ldmia r8, {r3, r4}
    stmia r8, {r3, r4}
    stmia r2!, {r3, r4}

    @ One word for the scratch memory: each word is added after a turn of the sum.
    put r8, SCRATCH
    movs r4, #32
    movs r5, #0
1:  ldr r3, [r8], #4
    add r5, r3, r5, ror #27
    subs r4, #1
    bne 1b
    stmia r2!, {r5, r12}
    str r2, [r1]

    @ The next test, if there is one.
    ldmia r1, {r2, r3, r4}
    put r5, COUNT
    cmp r4, r5
    beq finished
    adds r4, #1
    str r4, [r1, #8]
    add r4, r3, #88
    str r4, [r1, #4]

    @ r3 is its row: the frame's 8 words, r4 to r11, sp, control, configuration, handlers, and the scratch memory's
    @ first word and step.
    put r8, SCRATCH
    ldr r4, [r3, #80]
    ldr r5, [r3, #84]
    movs r6, #32
2:  str r4, [r8], #4
    add r4, r5
    subs r6, #1
    bne 2b

    put r8, 0xE000ED00
    ldr r4, [r3, #72]
    str r4, [r8, #0x14]
    ldr r4, [r8, #0x24]
    ubfx r4, r4, #0, #12
    ldr r5, [r3, #76]
    orrs r4, r5
    str r4, [r8, #0x24]
    movs r4, #0
    msr basepri, r4
    cpsie i
    ldr r4, [r3, #68]
    msr control, r4

    ldr r0, [r3, #64]
    subs r0, #32
    msr psp, r0
    ldmia r3!, {r4-r11}
    stmia r0!, {r4-r11}

    @ Set the greater-or-equal flags with a sum that carries out of each byte whose flag is 1. A chip takes them from
    @ the frame as well, so for a chip this changes nothing.
    ubfx r11, r11, #16, #4
    put r4, 0x00204081
    put r5, 0x01010101
    mul r11, r11, r4
    and r11, r11, r5
    rsb r11, r11, r11, lsl #8
    uadd8 r11, r11, r5
    ldmia r3!, {r4-r11}
    put r1, MAIN_STACK
    msr msp, r1
    mvn lr, #2
    dsb
    isb
    bx lr

finished:
    put r2, 0x600DF00D
    str r2, [r1, #12]
    b .
