@ Plays scenarios on the interrupt controller. In each one, eight exceptions get priorities and small jobs from a
@ table: ask for another one, call off another one, move the base priority, and so on. Every handler writes down what
@ it sees when it starts, between its two jobs, and when it ends. So the order of the handlers, the way that they
@ nest, and the controller's registers at each point are all in the log.
@
@ The checker writes the names in capitals before this text, from the chip's file. The table comes after it.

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

@ Words of a row: grouping, base priority, mask, stack, which ones start, and whether they start together. Then for
@ each of the eight: its number, its priority and its two jobs.
.equ ROW, 4 * (6 + 8 * 4)
.equ JOBS, FREE                 @ a copy of the row, whose jobs are done once
.equ WHO, FREE + 0x100          @ for each exception, its place among the eight and 1, or 0

@ Adds the register to the log.
.macro note reg
    str \reg, [r7], #4
.endm

reset:
    put r0, VARIABLES
    put r1, RECORDS
    str r1, [r0]
    put r2, FREE + 0x600
    msr psp, r2
    put r2, FREE + 0xC00        @ ten handlers may nest
    msr msp, r2
    put r11, TABLE
    put r10, COUNT
    put r9, 0xE000E000

scenario:
    put r0, VARIABLES
    ldr r7, [r0]
    put r1, LOG_END
    cmp r7, r1
    bhs finished
    cmp r10, #0
    bne 1f
finished:
    put r2, 0x600DF00D
    str r2, [r0, #12]
    b .
1:
    cpsid i
    @ Copy the row, and clear the list of who is who.
    mov r0, r11
    put r1, JOBS
    movs r2, #ROW / 4
2:  ldr r3, [r0], #4
    str r3, [r1], #4
    subs r2, #1
    bne 2b
    put r1, WHO
    movs r2, #64
    movs r3, #0
3:  str r3, [r1], #4
    subs r2, #1
    bne 3b

    @ Nothing enabled and nothing pending from before.
    mvn r3, #0
    movs r2, #0
4:  add r0, r9, r2, lsl #2
    str r3, [r0, #0x180]
    str r3, [r0, #0x280]
    adds r2, #1
    cmp r2, #(INTERRUPTS + 31) / 32
    bne 4b
    put r3, 0x0A000000
    str r3, [r9, #0xD04]
    ldr r3, [r9, #0xD2C]
    str r3, [r9, #0xD2C]

    put r8, JOBS
    ldr r3, [r8, #0]
    lsls r3, #8
    movt r3, #0x05FA
    str r3, [r9, #0xD0C]

    @ Each one's place, priority and permission.
    add r4, r8, #24
    movs r5, #0
5:  ldmia r4!, {r0, r1, r2, r3}
    put r2, WHO
    adds r3, r5, #1
    strb r3, [r2, r0]
    bl set_priority
    cmp r0, #16
    blt 6f
    sub r2, r0, #16
    lsrs r3, r2, #5
    and r2, #31
    mov r6, #1
    lsls r6, r2
    add r3, r9, r3, lsl #2
    str r6, [r3, #0x100]
6:  adds r5, #1
    cmp r5, #8
    bne 5b

    ldr r0, [r8, #12]
    msr control, r0
    isb
    ldr r0, [r8, #4]
    msr basepri, r0
    ldr r0, [r8, #20]
    cbnz r0, 7f
    ldr r0, [r8, #8]
    msr primask, r0
    isb
7:
    @ Ask for the ones that start.
    movs r5, #0
8:  ldr r0, [r8, #16]
    lsrs r0, r5
    lsls r0, #31
    beq 9f
    mov r0, r5
    bl ask
9:  adds r5, #1
    cmp r5, #8
    bne 8b
    ldr r0, [r8, #8]
    msr primask, r0
    dsb
    isb
    bl witness
    @ Let go of what is still held back.
    cpsie f
    movs r0, #0
    msr basepri, r0
    isb
    bl witness
    cpsie i
    isb
    bl witness
    movs r0, #0
    msr control, r0
    isb
    add r11, #ROW
    subs r10, #1
    b scenario

@ The main program's line in the log.
witness:
    put r6, VARIABLES
    mrs r3, primask
    cpsid i
    ldr r7, [r6]
    put r0, 0x7EAD0000
    note r0
    ldr r0, [r9, #0xD04]
    note r0
    mov r0, sp
    note r0
    str r7, [r6]
    msr primask, r3
    isb
    bx lr

@ Sets the priority of exception r0 to r1. Uses r2 and r3.
set_priority:
    cmp r0, #16
    blt 1f
    add r2, r9, #0x3F0
    strb r1, [r2, r0]
    bx lr
1:  cmp r0, #4
    blt 2f
    movw r2, #0xD14
    add r2, r9
    strb r1, [r2, r0]
2:  bx lr

@ Asks for the one at place r0 among the eight. Uses r1 to r3.
ask:
    add r1, r8, r0, lsl #4
    ldr r1, [r1, #24]
    cmp r1, #16
    blt 1f
    subs r1, #16
    lsrs r2, r1, #5
    and r1, #31
    movs r3, #1
    lsls r3, r1
    add r2, r9, r2, lsl #2
    str r3, [r2, #0x200]
    bx lr
1:  movs r3, #0
    cmp r1, #2
    it eq
    moveq r3, #0x80000000
    cmp r1, #14
    it eq
    moveq r3, #0x10000000
    cmp r1, #15
    it eq
    moveq r3, #0x04000000
    str r3, [r9, #0xD04]
    bx lr

@ Calls off the one at place r0.
call_off:
    add r1, r8, r0, lsl #4
    ldr r1, [r1, #24]
    cmp r1, #16
    blt 1f
    subs r1, #16
    lsrs r2, r1, #5
    and r1, #31
    movs r3, #1
    lsls r3, r1
    add r2, r9, r2, lsl #2
    str r3, [r2, #0x280]
    bx lr
1:  movs r3, #0
    cmp r1, #14
    it eq
    moveq r3, #0x08000000
    cmp r1, #15
    it eq
    moveq r3, #0x02000000
    str r3, [r9, #0xD04]
    bx lr

@ Every handler. Each line's place in the log is taken before the line is written, so a more urgent handler that comes
@ in the middle writes its own lines after it.
handler:
    push {r4-r11, lr}
    put r9, 0xE000E000
    put r8, JOBS
    mrs r4, ipsr
    mov r1, #0x50000000
    bl line
    put r1, WHO
    ldrb r5, [r1, r4]
    cbz r5, 9f
    subs r5, #1
    add r5, r8, r5, lsl #4
    add r5, #32                 @ its two jobs
    ldr r0, [r5]
    movs r1, #0
    str r1, [r5]
    bl job
    mov r1, #0x60000000
    bl line
    ldr r0, [r5, #4]
    movs r1, #0
    str r1, [r5, #4]
    bl job
9:  mov r1, #0x70000000
    bl line
    pop {r4-r11, pc}

@ One line in the log: what kind, with the exception; the state register; which interrupts are active; the base
@ priority; the hard fault's register; and the stack pointer. Uses r0 to r3, r6, r7, r12.
line:
    put r6, VARIABLES
1:  ldrex r7, [r6]
    add r2, r7, #24
    strex r3, r2, [r6]
    cmp r3, #0
    bne 1b
    orrs r1, r4
    note r1
    ldr r1, [r9, #0xD04]
    note r1
    ldr r1, [r9, #0x300]
    note r1
    mrs r1, basepri
    note r1
    ldr r1, [r9, #0xD2C]
    str r1, [r9, #0xD2C]
    note r1
    mov r1, sp
    note r1
    bx lr

@ Does the job r0: what to do in the low byte, then a place, then a priority. Uses r1 to r3, r12.
job:
    push {r4, lr}
    ubfx r4, r0, #0, #8
    ubfx r1, r0, #16, #8
    ubfx r0, r0, #8, #8
    cmp r4, #11
    bhi 99f
    tbb [pc, r4]
10: .byte (99f - 10b) / 2, (11f - 10b) / 2, (12f - 10b) / 2, (13f - 10b) / 2, (14f - 10b) / 2, (15f - 10b) / 2
    .byte (16f - 10b) / 2, (17f - 10b) / 2, (18f - 10b) / 2, (19f - 10b) / 2, (20f - 10b) / 2, (21f - 10b) / 2
11: bl ask
    b 99f
12: bl call_off
    b 99f
13: msr basepri, r1
    b 99f
14: cpsid i
    b 99f
15: cpsie i
    b 99f
16: add r2, r8, r0, lsl #4      @ another priority for another one
    ldr r0, [r2, #24]
    bl set_priority
    b 99f
17: add r2, r8, r0, lsl #4      @ by the trigger register, if it is an interrupt
    ldr r0, [r2, #24]
    subs r0, #16
    blt 99f
    str r0, [r9, #0xF00]
    b 99f
18: svc 0
    b 99f
19: cpsid f
    b 99f
20: msr basepri_max, r1
    b 99f
21: movs r1, #0
    msr basepri, r1
99: dsb
    isb
    pop {r4, pc}
