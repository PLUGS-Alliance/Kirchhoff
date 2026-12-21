//! A small kernel: a few tasks with fixed orders of urgency, a beat each millisecond, and nothing else.
//!
//! The control interrupt isn't a task. It stands above the kernel, and the kernel never masks it.

use crate::registers::*;
use core::arch::{asm, global_asm};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const TASKS: usize = 4;
pub const WORDS: usize = 128;
/// What stands at the far end of each task's stack. If it's gone, the stack ran over.
pub const FENCE: u32 = 0xFE4C_E0FF;

#[repr(C, align(8))]
pub struct Stacks(UnsafeCell<[[u32; WORDS]; TASKS]>);
unsafe impl Sync for Stacks {}

#[no_mangle]
pub static STACKS: Stacks = Stacks(UnsafeCell::new([[0; WORDS]; TASKS]));

struct Task {
    stack: AtomicU32,
    wakes: AtomicU32,
}

static TASK: [Task; TASKS] = [const { Task { stack: AtomicU32::new(0), wakes: AtomicU32::new(0) } }; TASKS];
static CURRENT: AtomicU32 = AtomicU32::new(0);
static NOW: AtomicU32 = AtomicU32::new(0);

/// Milliseconds since the start.
pub fn now() -> u32 {
    NOW.load(Relaxed)
}

/// Puts the task that calls it aside for so many milliseconds.
pub fn sleep(milliseconds: u32) {
    let me = &TASK[CURRENT.load(Relaxed) as usize % TASKS];
    me.wakes.store(now().wrapping_add(milliseconds), Relaxed);
    SCB_ICSR.set(1 << 28);
    unsafe { asm!("dsb", "isb") };
}

/// Whether each stack still has its fence.
pub fn fenced() -> bool {
    let stacks = STACKS.0.get() as *const [u32; WORDS];
    for k in 0..TASKS {
        if unsafe { core::ptr::read_volatile(stacks.add(k) as *const u32) } != FENCE {
            return false;
        }
    }
    true
}

/// Lays out the stacks, and turns the caller into the last task, which only sleeps. The first is the most urgent.
pub fn start(tasks: [extern "C" fn() -> !; TASKS - 1], beat: u32) -> ! {
    let stacks = STACKS.0.get() as *mut [u32; WORDS];
    for k in 0..TASKS {
        unsafe {
            let stack = stacks.add(k) as *mut u32;
            stack.write_volatile(FENCE);
            let mut top = stack.add(WORDS);
            if k < TASKS - 1 {
                top = top.sub(16);
                for word in 0..16 {
                    top.add(word).write_volatile(0);
                }
                top.add(13).write_volatile(0xFFFF_FFFF);
                // The address of a Thumb function has its lowest bit set, and a return from an exception must not.
                top.add(14).write_volatile(tasks[k] as usize as u32 & !1);
                top.add(15).write_volatile(1 << 24);
            }
            TASK[k].stack.store(top as u32, Relaxed);
        }
    }
    CURRENT.store(TASKS as u32 - 1, Relaxed);
    // The kernel's two exceptions are the least urgent of all.
    SCB_SHPR3.set(0xE0 << 24 | 0xF0 << 16);
    let mine = TASK[TASKS - 1].stack.load(Relaxed);
    unsafe { asm!("msr psp, {0}", "msr control, {1}", "isb", in(reg) mine, in(reg) 2) };
    // The count is unknown after a reset, and could hold the first beat back for 2^24 cycles, past the watchdog.
    SYST_RVR.set(beat - 1);
    SYST_CVR.set(0);
    SYST_CSR.set(7);
    loop {
        unsafe { asm!("wfi") };
    }
}

#[no_mangle]
extern "C" fn beat() {
    NOW.store(now().wrapping_add(1), Relaxed);
    SCB_ICSR.set(1 << 28);
}

/// Keeps the stack of the task that ran, and gives that of the most urgent one that is awake.
#[no_mangle]
extern "C" fn choose(stack: u32) -> u32 {
    TASK[CURRENT.load(Relaxed) as usize % TASKS].stack.store(stack, Relaxed);
    let now = now();
    let mut next = TASKS - 1;
    for k in 0..TASKS - 1 {
        if now.wrapping_sub(TASK[k].wakes.load(Relaxed)) < 1 << 31 {
            next = k;
            break;
        }
    }
    CURRENT.store(next as u32, Relaxed);
    TASK[next].stack.load(Relaxed)
}

global_asm!(
    ".syntax unified",
    ".thumb",
    ".global switch",
    ".type switch, %function",
    ".thumb_func",
    "switch:",
    "mrs r0, psp",
    "stmdb r0!, {{r4-r11}}",
    "push {{r3, lr}}",
    "bl choose",
    "pop {{r3, lr}}",
    "ldmia r0!, {{r4-r11}}",
    "msr psp, r0",
    "bx lr",
);
