//! The micro-inverter's firmware, for the STM32G431 on its schematic.
//!
//! The control code in `guard` and `wave` isn't written here. `build.py` takes it from the proved Rattle crate `control`
//! and leaves out the contracts. `settings` comes from the device file. What is here is the rest of a real program: the
//! clocks, the timers, the converters, the pins, a small kernel with three tasks, and a watchdog.
//!
//! The rule for every fault is the same: turn the drivers off, and stay off until five minutes of good mains have passed.
//!
//! The program carries a settings profile for each utility it is sold under. The first start of a locked chip reads a wire link
//! at the factory header J3 and writes its choice to the chip's one-time area. Every later start reads that alone, so neither a
//! changed link nor anything else changes it. Without a choice the inverter never feeds.

#![no_std]
#![no_main]

mod guard;
mod jump;
mod kernel;
mod registers;
mod relay;
mod settings;
mod track;
mod wave;

use crate::guard::Guard;
use crate::registers::*;
use crate::relay::{Flaw, Relays};
use crate::settings::*;
use crate::track::Track;
use crate::wave::{Command, Controller, Reading, Settings};
use core::arch::{asm, global_asm};
use core::cell::UnsafeCell;
use core::mem::{offset_of, MaybeUninit};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Each lies in a block of memory of its own, for the memory protection guards whole blocks.
#[repr(C, align(512))]
struct Own<T>(UnsafeCell<MaybeUninit<T>>);
const _: () = assert!(size_of::<Own<Settings>>() == 512 && size_of::<Own<Controller>>() == 512);
/// Only `main` before the interrupt is on, and then only the interrupt, touch what is in one.
unsafe impl<T> Sync for Own<T> {}

#[no_mangle]
static CONTROLLER: Own<Controller> = Own(UnsafeCell::new(MaybeUninit::uninit()));
/// In RAM, so that the rig can ask for less power. Once the program has started, nothing in it can write here.
#[no_mangle]
static SETUP: Own<Settings> = Own(UnsafeCell::new(MaybeUninit::uninit()));

/// Where the guard's fields lie in `CONTROLLER`, the drive in `SETUP`, how many words each task's stack has, where the
/// relays' step, the ramp, the tracker and the mains' own half-cycle lie in `CONTROLLER`, and last the guard's three other
/// counts, for whoever looks at the program from outside.
#[no_mangle]
#[used]
static WHERE: [u32; 16] = [
    (offset_of!(Controller, guard) + offset_of!(Guard, tripped)) as u32,
    (offset_of!(Controller, guard) + offset_of!(Guard, far)) as u32,
    (offset_of!(Controller, guard) + offset_of!(Guard, low)) as u32,
    (offset_of!(Controller, guard) + offset_of!(Guard, good)) as u32,
    offset_of!(Settings, drive) as u32,
    kernel::WORDS as u32,
    (offset_of!(Controller, relays) + offset_of!(Relays, step)) as u32,
    (offset_of!(Controller, relays) + offset_of!(Relays, left)) as u32,
    offset_of!(Controller, risen) as u32,
    (offset_of!(Controller, track) + offset_of!(Track, aim)) as u32,
    (offset_of!(Controller, track) + offset_of!(Track, base)) as u32,
    offset_of!(Controller, own) as u32,
    offset_of!(Controller, pace) as u32,
    (offset_of!(Controller, guard) + offset_of!(Guard, high)) as u32,
    (offset_of!(Controller, guard) + offset_of!(Guard, aside)) as u32,
    (offset_of!(Controller, guard) + offset_of!(Guard, sag)) as u32,
];

/// Passes of the control interrupt, and what keeps the inverter off, one bit for each reason.
static TICKS: AtomicU32 = AtomicU32::new(0);
#[no_mangle]
static HOLD: AtomicU32 = AtomicU32::new(0);
/// What is wrong with the relays' contacts: 1 for the line's welded, 2 for the neutral's, 3 for both, 4 for one that stays open.
#[no_mangle]
static FLAW: AtomicU32 = AtomicU32::new(0);
/// The last time at which the slow task had looked at something.
static SEEN: AtomicU32 = AtomicU32::new(0);

const HOT: u32 = 1;
const SPOILED: u32 = 2;
const UNLOCKED: u32 = 4;
const NO_PROFILE: u32 = 8;

/// The settings profile that this chip keeps, by its place in `PROFILES`, or 255 for none.
#[no_mangle]
static PROFILE: AtomicU32 = AtomicU32::new(255);

fn port(pin: Pin, register: u32) -> Register {
    Register(PORTS[pin.port] + register)
}

/// The bit that sets a pin, and the one that clears it.
const fn up(pin: Pin) -> u32 {
    1 << pin.number
}

const fn down(pin: Pin) -> u32 {
    1 << pin.number + 16
}

/// What one write to each port makes of the pins that are named.
const fn write(which: usize, high: &[Pin], low: &[Pin]) -> u32 {
    let mut word = 0;
    let mut k = 0;
    while k < high.len() {
        if high[k].port == which {
            word |= up(high[k]);
        }
        k += 1;
    }
    k = 0;
    while k < low.len() {
        if low[k].port == which {
            word |= down(low[k]);
        }
        k += 1;
    }
    word
}

/// Sets and clears pins on both ports.
macro_rules! pins {
    ([$($high:expr),*], [$($low:expr),*]) => {{
        const A: u32 = write(0, &[$($high),*], &[$($low),*]);
        const B: u32 = write(1, &[$($high),*], &[$($low),*]);
        if A != 0 {
            Register(PORTS[0] + BSRR).set(A);
        }
        if B != 0 {
            Register(PORTS[1] + BSRR).set(B);
        }
    }};
}

/// Everything off, whatever else is wrong.
fn safe() {
    pins!([DISABLE], [A_HIGH, A_LOW, B_HIGH, B_LOW, RELAY_LINE, RELAY_NEUTRAL]);
}

/// The power stage off, and the relays as ordered.
fn rest(command: Command) {
    pins!([DISABLE], [A_HIGH, A_LOW, B_HIGH, B_LOW]);
    if command.first {
        pins!([RELAY_LINE], []);
    } else {
        pins!([], [RELAY_LINE]);
    }
    if command.second {
        pins!([RELAY_NEUTRAL], []);
    } else {
        pins!([], [RELAY_NEUTRAL]);
    }
}

/// Gives the power stage its orders until the next tick.
fn apply(command: Command) {
    if !command.run {
        rest(command);
        TIM1_CCR1.set(0);
        TIM2_CCR3.set(0);
        return;
    }
    TIM1_CCR1.set(command.duty);
    TIM2_CCR3.set(command.duty);
    // The power stage runs only with both contacts closed. Each tick says so anew, whatever became of a pin.
    if !command.bridge {
        pins!([RELAY_LINE, RELAY_NEUTRAL], [DISABLE, A_HIGH, A_LOW, B_HIGH, B_LOW]);
    } else if command.positive {
        pins!([], [A_LOW, B_HIGH]);
        pins!([A_HIGH, B_LOW, RELAY_LINE, RELAY_NEUTRAL], [DISABLE]);
    } else {
        pins!([], [A_HIGH, B_LOW]);
        pins!([B_HIGH, A_LOW, RELAY_LINE, RELAY_NEUTRAL], [DISABLE]);
    }
}

/// 20,000 times a second, when the converter has its readings.
#[no_mangle]
extern "C" fn control() {
    Register(ADC2 + ISR).set(1 << 5 | 1 << 6);
    let reading = Reading {
        line: Register(ADC2 + JDR1).get() as u16,
        neutral: Register(ADC2 + JDR1 + 4).get() as u16,
        panel: Register(ADC2 + JDR1 + 8).get() as u16,
        current: Register(ADC1 + DR).get() as u16,
        link: Register(ADC2 + JDR1 + 12).get() as u16,
    };
    MPU_RASR.set(OPEN);
    let controller = unsafe { (*CONTROLLER.0.get()).assume_init_mut() };
    if HOLD.load(Relaxed) != 0 {
        controller.guard = Guard::new();
    }
    let setup = unsafe { (*SETUP.0.get()).assume_init_ref() };
    apply(controller.tick(setup, reading));
    FLAW.store(match controller.relays.flaw {
        Flaw::Nothing => 0,
        Flaw::LineWelded => 1,
        Flaw::NeutralWelded => 2,
        Flaw::BothWelded => 3,
        Flaw::StaysOpen => 4,
    }, Relaxed);
    MPU_RASR.set(READ_ONLY);
    TICKS.store(TICKS.load(Relaxed).wrapping_add(1), Relaxed);
}

/// The most urgent task: the heat in the box, and the watchdog, which it feeds only while the rest is well.
extern "C" fn watch() -> ! {
    let mut ticks = TICKS.load(Relaxed);
    let (mut hot, mut cool) = (0, 0);
    loop {
        kernel::sleep(1);
        if Register(ADC2 + ISR).get() & 4 != 0 {
            let value = Register(ADC2 + DR).get();
            // A hot thermistor pulls the pin down. One that has come off leaves it up.
            if value <= HOT_STEPS || value >= LOOSE_STEPS {
                hot += 1;
                cool = 0;
            } else {
                cool += 1;
                hot = 0;
            }
            if hot >= 5 {
                HOLD.fetch_or(HOT, Relaxed);
            }
            if cool >= 1000 {
                HOLD.fetch_and(!HOT, Relaxed);
            }
        }
        Register(ADC2 + CR).on(1 << 2);

        let new = TICKS.load(Relaxed);
        let alive = new.wrapping_sub(ticks) >= TICKS_LEAST && kernel::now().wrapping_sub(SEEN.load(Relaxed)) < 1000;
        ticks = new;
        if alive {
            IWDG_KR.set(0xAAAA);
        }
    }
}

/// Says what the inverter does. While it feeds the wires it is lit, with a short wink for each tenth of the rated power, and then a pause.
/// While it waits it blinks slowly. If something is wrong, it gives so many flashes as its number, and then a longer pause: 1 to 4 for the
/// relays' contacts, 5 for heat, 6 for a damaged program, 7 for a chip that the factory hasn't locked, 8 for no settings profile.
extern "C" fn lamp() -> ! {
    let mut count = 0u32;
    loop {
        kernel::sleep(100);
        count = count.wrapping_add(1);
        let waits = Register(PORTS[DISABLE.port] + 0x14).get() >> DISABLE.number & 1 == 1;
        let hold = HOLD.load(Relaxed);
        let flaw = FLAW.load(Relaxed);
        let wrong = if hold & UNLOCKED != 0 { 7 } else if hold & NO_PROFILE != 0 { 8 } else if hold & SPOILED != 0 { 6 } else if flaw != 0 { flaw } else if hold != 0 { 5 } else { 0 };
        let place = count % 48;
        let lit = if wrong != 0 {
            place & 3 < 2 && place >> 2 < wrong
        } else if waits {
            count % 10 < 5
        } else {
            // The share of the rated power that the ramp and the tracker allow now. The interrupt writes it in one go.
            let share = unsafe { (&raw const (*(CONTROLLER.0.get() as *const Controller)).share).read_volatile() };
            place & 3 != 1 || place >> 2 >= (share.min(65536) * 10 + 32768) / 65536
        };
        if lit {
            pins!([LAMP], []);
        } else {
            pins!([], [LAMP]);
        }
    }
}

extern "C" {
    static __image_end: u32;
    static __vectors: u32;
}

/// Reads the whole program over and over, a little at a time, and looks at the fences of the stacks.
extern "C" fn read_over() -> ! {
    let start = &raw const __vectors as *const u32;
    let end = &raw const __image_end as *const u32;
    let mut at = start;
    let mut sum = 0xFFFF_FFFFu32;
    loop {
        for _ in 0..16 {
            if at == end {
                // The build put the sum behind the program.
                if unsafe { end.read_volatile() } != sum || !kernel::fenced() {
                    HOLD.fetch_or(SPOILED, Relaxed);
                }
                at = start;
                sum = 0xFFFF_FFFF;
            }
            sum = sum.rotate_left(5) ^ unsafe { at.read_volatile() };
            sum = sum.wrapping_mul(0x9E37_79B1);
            at = unsafe { at.add(1) };
        }
        SEEN.store(kernel::now(), Relaxed);
        kernel::sleep(1);
    }
}

/// Waits at least so many cycles. A turn takes three or more: one to count, and two or more to jump back. The loop is in the chip's own
/// instructions, because the compiler unrolled a short loop of `nop`s, and then a turn took one cycle and not four.
fn pause(cycles: u32) {
    unsafe { asm!("2:", "subs {0}, {0}, #1", "bne 2b", inout(reg) cycles / 3 + 1 => _, options(nomem, nostack)) };
}

fn clocks() {
    RCC_APB1ENR1.on(1 << 28);
    // The stronger supply for the core, and the flash's waits, both before the clock goes up.
    PWR_CR5.off(1 << 8);
    FLASH_ACR.field(0, 4, FLASH_WAITS);
    FLASH_ACR.on(1 << 8 | 1 << 9 | 1 << 10);
    while FLASH_ACR.get() & 15 != FLASH_WAITS {}
    RCC_CR.on(1 << 16);
    RCC_CR.wait(1 << 17);
    RCC_PLLCFGR.set(3 | (LOOP_DIVIDE - 1) << 4 | LOOP_TIMES << 8 | 1 << 24);
    RCC_CR.on(1 << 24);
    RCC_CR.wait(1 << 25);
    // Half the speed for a moment, as the manual asks above 80 MHz.
    RCC_CFGR.field(4, 4, 8);
    RCC_CFGR.field(0, 2, 3);
    while RCC_CFGR.get() >> 2 & 3 != 3 {}
    pause(400);
    RCC_CFGR.field(4, 4, 0);
    // If the crystal stops, the chip turns to its own clock and calls `crash`.
    RCC_CR.on(1 << 19);
}

fn output(pin: Pin) {
    port(pin, MODER).field(2 * pin.number, 2, 1);
}

fn lend(pin: Pin, role: u32) {
    port(pin, AFR + 4 * (pin.number / 8)).field(4 * (pin.number % 8), 4, role);
    port(pin, MODER).field(2 * pin.number, 2, 2);
}

fn timers() {
    RCC_APB2ENR.on(1 << 11);
    RCC_APB1ENR1.on(1 << 0 | 1 << 4);
    for (timer, modes, channel) in [(TIM1, CCMR1, 0), (TIM2, CCMR2, 8)] {
        Register(timer + ARR).set(TOP - 1);
        // High from the start of a period until the compare value, which changes only between two periods.
        Register(timer + modes).set(6 << 4 | 1 << 3);
        Register(timer + CCER).set(1 << channel);
        Register(timer + EGR).set(1);
    }
    Register(TIM1 + BDTR).set(1 << 15);
    // The second switch follows the first by half a period.
    Register(TIM2 + CNT).set(TOP / 2);
    Register(TIM6 + PSC).set(0);
    Register(TIM6 + ARR).set(TICK_CYCLES - 1);
    Register(TIM6 + CR2).set(2 << 4);
    lend(FIRST, 6);
    lend(SECOND, 10);
}

fn run_timers() {
    Register(TIM1 + CR1).set(1 << 7 | 1);
    Register(TIM2 + CR1).set(1 << 7 | 1);
    Register(TIM6 + CR1).set(1);
}

fn sampling(converter: u32, channel: u32, code: u32) {
    if channel < 10 {
        Register(converter + SMPR1).field(3 * channel, 3, code);
    } else {
        Register(converter + SMPR2).field(3 * (channel - 10), 3, code);
    }
}

fn converters() {
    RCC_APB2ENR.on(1 << 0);
    // The amplifier: its plus input is the current's pin, 32 times, and its output goes to the first converter inside.
    OPAMP1_CSR.set(2 << 5 | 1 << 7 | 1 << 8 | 4 << 14);
    OPAMP1_CSR.on(1);
    RCC_AHB2ENR.on(1 << 13);
    // A quarter of the processor's clock.
    ADC_CCR.set(3 << 16);
    for converter in [ADC1, ADC2] {
        let control = Register(converter + CR);
        control.set(0);
        control.set(1 << 28);
        pause(21 * CYCLES_IN_MICROSECOND);
        control.set(1 << 28 | 1 << 31);
        while control.get() >> 31 == 1 {}
        // Four of the converter's clocks, as ST's manual asks between the calibration's end and turning it on (RM0440, 21.4).
        pause(16);
        control.set(1 << 28 | 1);
        Register(converter + ISR).wait(1);
    }
    // The current: 32 conversions in a row from each start, and their mean.
    sampling(ADC1, CHANNEL_CURRENT, 3);
    Register(ADC1 + SQR1).set(CHANNEL_CURRENT << 6);
    Register(ADC1 + CFGR2).set(1 | 4 << 2 | 5 << 5);
    Register(ADC1 + CFGR).set(13 << 5 | 1 << 10 | 1 << 12);
    Register(ADC1 + CR).on(1 << 2);
    // The four voltages that the control code needs, and an interrupt when the last is there.
    for channel in [CHANNEL_LINE, CHANNEL_NEUTRAL, CHANNEL_PANEL, CHANNEL_LINK, CHANNEL_HEAT] {
        sampling(ADC2, channel, SAMPLING);
    }
    Register(ADC2 + SQR1).set(CHANNEL_HEAT << 6);
    Register(ADC2 + CFGR).set(1 << 12);
    Register(ADC2 + JSQR).set(3 | 14 << 2 | 1 << 7 | CHANNEL_LINE << 9 | CHANNEL_NEUTRAL << 15 | CHANNEL_PANEL << 21 | CHANNEL_LINK << 27);
    Register(ADC2 + IER).set(1 << 6);
    Register(ADC2 + CR).on(1 << 3);
}

#[no_mangle]
extern "C" fn main() -> ! {
    RCC_AHB2ENR.on(1 << 0 | 1 << 1);
    safe();
    for pin in [DISABLE, A_HIGH, A_LOW, B_HIGH, B_LOW, RELAY_LINE, RELAY_NEUTRAL, LAMP] {
        output(pin);
    }
    clocks();
    let lock = locked();
    let mut settings = SETTINGS;
    match chosen(lock) {
        Some(k) => {
            settings.limits = PROFILES[k];
            PROFILE.store(k as u32, Relaxed);
        }
        None => {
            HOLD.fetch_or(NO_PROFILE, Relaxed);
        }
    }
    unsafe {
        (*SETUP.0.get()).write(settings);
        (*CONTROLLER.0.get()).write(Controller::new(&settings));
    }
    guard_memory();
    if !lock {
        HOLD.fetch_or(UNLOCKED, Relaxed);
    }
    timers();
    converters();
    // The control interrupt is the most urgent of all.
    NVIC_IPR4.set(0);
    NVIC_ISER0.set(1 << 18);
    run_timers();
    IWDG_KR.set(0xCCCC);
    IWDG_KR.set(0x5555);
    IWDG_PR.set(0);
    IWDG_RLR.set(DOG_BEATS - 1);
    while IWDG_SR.get() != 0 {}
    IWDG_KR.set(0xAAAA);
    kernel::start([watch, lamp, read_over], 1000 * CYCLES_IN_MICROSECOND)
}

/// Whether the factory has locked the chip: the debug port is shut for good, the chip starts from this program and nowhere else, and no
/// page of it can be written. A chip that isn't locked could hold any program, so this one refuses to feed the wires from it.
fn locked() -> bool {
    FLASH_OPTR.get() & 0x0C00_00FF == 0x0800_00CC && FLASH_WRP1AR.get() & 0x003F_003F == 0x003F_0000 && FLASH_SEC1R.get() & 1 << 16 != 0
}

/// What a record of the choice holds in its first word, besides the profile's place. The second word is the first turned over.
const MARK: u32 = 0x5A5A_0000;

/// The settings profile that this chip keeps. A record in the one-time area says which. If there is none yet and the chip is
/// locked, the wire link at the header picks one, and the record is written: from then on it stays. A record that doesn't read
/// right, a link that picks none, or a chip that isn't locked yet, and there is no profile.
fn chosen(lock: bool) -> Option<usize> {
    let record = |k: u32| unsafe { ((ONE_TIME + 4 * k) as *const u32).read_volatile() };
    if record(0) == 0xFFFF_FFFF && record(1) == 0xFFFF_FFFF {
        let k = strap()?;
        if !lock {
            return None;
        }
        write_once(MARK | k as u32, !(MARK | k as u32));
    }
    let (first, second) = (record(0), record(1));
    let k = (first & 0xFF) as usize;
    if second != !first || first & 0xFFFF_FF00 != MARK || k >= PROFILES.len() {
        return None;
    }
    Some(k)
}

/// The header J3 holds the debug port's two pins, IO and CK, beside the supply V and the ground G. A wire from one of the two to
/// V or to G picks a profile: IO to G the first, IO to V the second, CK to G the third, CK to V the fourth. No wire, or two, picks
/// none. Each pin is read pulled up and then pulled down: a wire holds it either way, and an open pin follows the pull.
fn strap() -> Option<usize> {
    const IO: u32 = 13;
    const CK: u32 = 14;
    let a = PORTS[0];
    let (modes, pulls) = (Register(a + MODER).get(), Register(a + PUPDR).get());
    let both = 3 << 2 * IO | 3 << 2 * CK;
    Register(a + MODER).set(modes & !both);
    Register(a + PUPDR).set(pulls & !both | 1 << 2 * IO | 1 << 2 * CK);
    pause(100 * CYCLES_IN_MICROSECOND);
    let up = Register(a + IDR).get();
    Register(a + PUPDR).set(pulls & !both | 2 << 2 * IO | 2 << 2 * CK);
    pause(100 * CYCLES_IN_MICROSECOND);
    let down = Register(a + IDR).get();
    Register(a + PUPDR).set(pulls);
    Register(a + MODER).set(modes);
    // For each pin: open, or held low, or held high.
    let held = |pin: u32| -> Option<Option<bool>> {
        match (up >> pin & 1, down >> pin & 1) {
            (1, 0) => Some(None),
            (0, 0) => Some(Some(false)),
            (1, 1) => Some(Some(true)),
            _ => None,
        }
    };
    match (held(IO)?, held(CK)?) {
        (Some(false), None) => Some(0),
        (Some(true), None) => Some(1),
        (None, Some(false)) => Some(2),
        (None, Some(true)) => Some(3),
        _ => None,
    }
}

/// Writes one double word at the start of the one-time area, by the flash's program step.
fn write_once(low: u32, high: u32) {
    FLASH_KEYR.set(0x4567_0123);
    FLASH_KEYR.set(0xCDEF_89AB);
    while FLASH_SR.get() & 1 << 16 != 0 {}
    FLASH_SR.set(0xFFFF);
    FLASH_CR.set(1);
    unsafe {
        (ONE_TIME as *mut u32).write_volatile(low);
        ((ONE_TIME + 4) as *mut u32).write_volatile(high);
    }
    while FLASH_SR.get() & 1 << 16 != 0 {}
    FLASH_CR.set(1 << 31);
}

/// From here on the limits are read-only for everything in the chip, and a write to them is a crash. The controller can be written only
/// while its interrupt runs.
fn guard_memory() {
    MPU_RNR.set(0);
    MPU_RBAR.set(SETUP.0.get() as u32);
    MPU_RASR.set(READ_ONLY);
    MPU_RNR.set(1);
    MPU_RBAR.set(CONTROLLER.0.get() as u32);
    MPU_RASR.set(READ_ONLY);
    MPU_CTRL.set(1 | 1 << 2);
    unsafe { asm!("dsb", "isb") };
}

/// A block of 512 bytes that holds no program: read-only, or open to the program's own code.
const READ_ONLY: u32 = 1 << 28 | 6 << 24 | 8 << 1 | 1;
const OPEN: u32 = 1 << 28 | 1 << 24 | 8 << 1 | 1;

/// Any fault that the processor sees, a crystal that stopped, and any panic. The watchdog does the rest.
#[no_mangle]
extern "C" fn crash() -> ! {
    // It may have come before the ports had their clock. Until then, a resistor on the board holds the drivers off.
    RCC_AHB2ENR.on(1 << 0 | 1 << 1);
    safe();
    output(DISABLE);
    unsafe { asm!("cpsid i") };
    loop {
        safe();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    crash()
}

extern "C" {
    fn __stack_top();
    fn reset();
    fn switch();
    fn beat();
}

// The start, in the processor's own words. In Rust, two names of the linker count as two places, and the compiler may
// leave out the question of whether a part is empty.
global_asm!(
    ".syntax unified",
    ".thumb",
    ".global reset",
    ".type reset, %function",
    ".thumb_func",
    "reset:",
    "ldr r0, =__bss_start",
    "ldr r1, =__bss_end",
    "movs r2, #0",
    "2: cmp r0, r1",
    "bhs 3f",
    "str r2, [r0], #4",
    "b 2b",
    "3: ldr r0, =__data_start",
    "ldr r1, =__data_end",
    "ldr r2, =__data_load",
    "4: cmp r0, r1",
    "bhs 5f",
    "ldr r3, [r2], #4",
    "str r3, [r0], #4",
    "b 4b",
    "5: bl main",
    "udf #0",
);

extern "C" fn fault() {
    crash()
}

#[link_section = ".vectors"]
#[no_mangle]
#[used]
static VECTORS: [unsafe extern "C" fn(); 16 + 64] = {
    let mut table: [unsafe extern "C" fn(); 16 + 64] = [fault; 16 + 64];
    table[0] = __stack_top;
    table[1] = reset;
    table[14] = switch;
    table[15] = beat;
    table[16 + 18] = control;
    table
};
