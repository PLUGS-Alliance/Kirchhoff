@ Tries the memory protection unit. Each scene sets four regions from a table, turns the unit on, and makes one access
@ at one address, with or without privilege: a load, a store, a jump, or an exception whose frame goes there. Every
@ handler writes down what it sees, and so does the main program after each scene.
@
@ The program has a region for the processor's own registers. Arm's manual says that the unit never looks there (DDI
@ 0403E.e, B3.5.1), but Renode's does. The tests of the crate cortex hold that rule.
@
@ The checker writes the names in capitals before this text, from the chip's file. The table comes after it.

.syntax unified
.thumb

vectors:
    .word MAIN_STACK
    .word reset - vectors + CODE + 1
    .rept 2
    .word trouble - vectors + CODE + 1
    .endr
    .rept 3
    .word trouble - vectors + CODE + 1
    .endr
    .rept 4
    .word trouble - vectors + CODE + 1
    .endr
    .word call - vectors + CODE + 1
    .rept 4 + INTERRUPTS
    .word trouble - vectors + CODE + 1
    .endr

.macro put reg, value
    movw \reg, #((\value) & 0xffff)
    movt \reg, #((\value) >> 16)
.endm

.equ ROW, 48                    @ the control word, four regions of two words, the address, the way, the rights
.equ FILL, 0x47704770           @ `bx lr`, twice

reset:
    put r8, VARIABLES
    put r7, RECORDS
    put r9, 0xE000E000
    put r11, TABLE
    put r10, COUNT
    put r0, 0x00070000
    str r0, [r9, #0xD24]
    put r0, ARENA
    put r1, FILL
    mov r2, #1024
1:  str r1, [r0], #4
    subs r2, #1
    bne 1b
    @ The program's own regions, above the four that change: the processor's registers, its code, its records, and its
    @ stack and variables.
    put r0, 0xE0000000 + 16 + 4
    str r0, [r9, #0xD9C]
    put r0, 0x13000027
    str r0, [r9, #0xDA0]
    put r0, CODE + 16 + 5
    str r0, [r9, #0xD9C]
    put r0, CODE_SHAPE
    str r0, [r9, #0xDA0]
    put r0, RAM + 0x2000 + 16 + 6
    str r0, [r9, #0xD9C]
    put r0, 0x130B0019
    str r0, [r9, #0xDA0]
    put r0, RAM + 16 + 7
    str r0, [r9, #0xD9C]
    put r0, 0x130B1E19
    str r0, [r9, #0xDA0]

scene:
    str r7, [r8]
    str r10, [r8, #8]
    put r0, LOG_END
    cmp r7, r0
    bhs finished
    cmp r10, #0
    bne 2f
finished:
    put r0, 0x600DF00D
    str r0, [r8, #12]
    b .
2:  add r1, r11, #4
    movs r2, #0
3:  ldmia r1!, {r3, r4}
    orr r3, r3, #16
    orr r3, r3, r2
    str r3, [r9, #0xD9C]
    str r4, [r9, #0xDA0]
    adds r2, #1
    cmp r2, #4
    bne 3b
    ldr r5, [r11, #36]
    ldr r4, [r11, #40]
    mvn r6, #0x5A
    msr psp, r5
    ldr r0, [r11]
    str r0, [r9, #0xD94]
    dsb
    isb
    ldr r0, [r11, #44]
    msr control, r0
    isb
    tbb [pc, r4]
ways:
    .byte (way0 - ways) / 2, (way1 - ways) / 2, (way2 - ways) / 2, (way3 - ways) / 2
    .byte (way4 - ways) / 2, (way5 - ways) / 2, (way6 - ways) / 2, (way7 - ways) / 2
    .byte (way8 - ways) / 2, (way9 - ways) / 2, (way9 - ways) / 2, 0
way0:
    ldrb r6, [r5]
    b after
way1:
    ldrh r6, [r5]
    b after
way2:
    ldr r6, [r5]
    b after
way3:
    strb r6, [r5]
    b after
way4:
    strh r6, [r5]
    b after
way5:
    str r6, [r5]
    b after
way6:
    orr r0, r5, #1
    blx r0
    b after
way7:
    ldrt r6, [r5]
    b after
way8:
    strt r6, [r5]
    b after
way9:
    svc #1
after:
    movs r4, #99
    svc #0
    b .

@ Adds a handler's line to the log: which one, the faults, the address if it is valid, the hard fault's register, where
@ the program stood if a frame is there, and the way back.
.macro line
    mrs r0, ipsr
    orr r0, r0, #0x50000000
    str r0, [r7], #4
    ldr r1, [r9, #0xD28]
    str r1, [r7], #4
    movs r2, #0
    lsls r3, r1, #24
    it mi
    ldrmi r2, [r9, #0xD34]
    str r2, [r7], #4
    ldr r2, [r9, #0xD2C]
    str r2, [r7], #4
    movs r2, #0
    tst r1, #0x18
    bne 1f
    tst lr, #4
    ite eq
    mrseq r3, msp
    mrsne r3, psp
    ldr r2, [r3, #24]
1:  str r2, [r7], #4
    str lr, [r7], #4
    str r1, [r9, #0xD28]
    ldr r2, [r9, #0xD2C]
    str r2, [r9, #0xD2C]
.endm

call:
    cmp r4, #99
    beq leave
    line
    @ The last way takes the program's privilege away before its frame is read back.
    cmp r4, #10
    bne 2f
    cmn lr, #3
    bne 2f
    movs r0, #3
    msr control, r0
    isb
2:  bx lr

trouble:
    line
@ Goes back to the main program, whatever is on the stacks.
leave:
    movs r1, #0
    msr control, r1
    isb
    put r0, MAIN_STACK - 32
    mov sp, r0
    str r1, [sp]
    str r1, [sp, #4]
    str r1, [sp, #8]
    str r1, [sp, #12]
    str r1, [sp, #16]
    str r1, [sp, #20]
    adr.w r2, next
    str r2, [sp, #24]
    mov r2, #0x01000000
    str r2, [sp, #28]
    mvn r0, #6
    bx r0

next:
    movs r0, #0
    str r0, [r9, #0xD94]
    dsb
    isb
    put r0, 0x7EAD0000
    orr r0, r0, r10
    str r0, [r7], #4
    str r6, [r7], #4
    bic r1, r5, #3
    ldr r0, [r1]
    str r0, [r7], #4
    @ Put back what the scene may have stored over, frames and all.
    put r0, ARENA
    put r2, FILL
    subs r1, #80
    cmp r1, r0
    it lo
    movlo r1, r0
    movs r3, #24
4:  str r2, [r1], #4
    subs r3, #1
    bne 4b
    add r11, #ROW
    subs r10, #1
    b scene
