@ Starts the chip's watchdog, feeds it a few times, and then counts milliseconds until it bites. The count is in RAM,
@ which a watchdog's reset leaves alone, so the program finds it there when it starts again.
@
@ The checker writes the names in capitals before this text, from the chip's file and the case.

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

reset:
    put r7, VARIABLES
    ldr r0, [r7]
    put r1, 0xB17E0001
    cmp r0, r1
    bne first
    put r2, 0x600DF00D
    str r2, [r7, #12]
    b .

first:
    str r1, [r7]
    movs r0, #0
    str r0, [r7, #4]
    @ A tick each millisecond.
    put r6, 0xE000E010
    put r0, HERTZ / 1000 - 1
    str r0, [r6, #4]
    str r0, [r6, #8]
    movs r0, #5
    str r0, [r6]

    put r5, WATCHDOG
.if KIND == 1
    @ ST's, in the order of its manual: start, open the registers, set the divider and the count, wait until they have
    @ arrived, and feed. It counts from 0xFFF until it is first fed. With a window, writing the window feeds it, and
    @ to feed it again at once would be too early.
    movw r0, #0xCCCC
    str r0, [r5]
    movw r0, #0x5555
    str r0, [r5]
    put r0, PRESCALER
    str r0, [r5, #4]
    put r0, RELOAD
    str r0, [r5, #8]
1:  ldr r0, [r5, #12]
    cmp r0, #0
    bne 1b
    movw r4, #0xAAAA
    mov r3, r5
.if WINDOW != 0xFFF
    put r0, WINDOW
    str r0, [r5, #16]
.elseif FIRST_FEED != 0
    str r4, [r3]
.endif
.else
    @ Nordic's: set the count, use one request, start.
    put r0, RELOAD
    str r0, [r5, #0x504]
    movs r0, #1
    str r0, [r5, #0x508]
    str r0, [r5]
    put r4, 0x6E524635
    add r3, r5, #0x600
.endif

    @ Feed it so many times, so many milliseconds apart.
    put r2, FEEDS
    cbz r2, count
feeding:
    put r1, APART
    movs r0, #0
    str r0, [r7, #8]
3:  ldr r0, [r6]
    lsls r0, #15
    bpl 3b
    ldr r0, [r7, #8]
    adds r0, #1
    str r0, [r7, #8]
    subs r1, #1
    bne 3b
    str r4, [r3]
    subs r2, #1
    bne feeding

    @ Now count.
count:
    movs r1, #0
4:  ldr r0, [r6]
    lsls r0, #15
    bpl 4b
    adds r1, #1
    str r1, [r7, #4]
    b 4b

stuck:
    b .
