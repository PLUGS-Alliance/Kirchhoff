//! A microcontroller with a Cortex-M4, made from its chip's file.
//!
//! Nothing in this crate knows a chip. `facts::read` takes a file from `chips/`, and `Chip::new` builds the processor,
//! the interrupt controller, the memories and the parts that the file lists. What the architecture fixes for every
//! Cortex-M4 is in the code: the instructions, the exceptions and the addresses of the system control registers.
//!
//! The model never guesses. Where it can't know what the chip would do, it stops, and `Chip::halt` says why.

pub mod cpu;
pub mod decode;
pub mod facts;
pub mod mpu;
pub mod nvic;
#[cfg(test)]
mod tests;
pub mod watchdog;

use cpu::Trap;
use decode::{Kind, Op, FRESH};
use facts::{Facts, PartKind};
use mpu::{Access, Flaw, Right};
use nvic::{Asked, Nvic};
use watchdog::{Independent, Requests};

/// Why the chip started again.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cause {
    Power,
    /// The program asked for it.
    Program,
    /// The part of this place in the chip's file.
    Part(usize),
}

enum Part {
    Independent(Independent),
    Requests(Requests),
}

struct Memory {
    bytes: Vec<u8>,
    /// A store is a mistake, unless the flash's own controller makes it.
    fixed: bool,
    /// A program has run from here, so a store may change an instruction that is known already.
    ran: bool,
}

/// An address at which a memory answers. One memory may have several.
#[derive(Clone, Copy)]
struct Window {
    base: u32,
    size: u32,
    memory: usize,
}

pub struct Chip {
    facts: Facts,
    memories: Vec<Memory>,
    windows: Vec<Window>,
    parts: Vec<Part>,
    nvic: Nvic,

    /// The registers. The stack pointer here is the one in use.
    r: [u32; 16],
    other: u32,
    on_process: bool,
    unprivileged: bool,
    /// Where the next instruction stands, and where the one after it will.
    at: u32,
    next: u32,
    /// The exception whose handler runs, or 0.
    running: u32,
    n: bool,
    z: bool,
    c: bool,
    v: bool,
    q: bool,
    lanes: u8,
    thumb: bool,
    /// The place in an if-then block.
    block: u8,
    exclusive: bool,
    event: bool,
    sleeping: bool,
    awaits_event: bool,
    /// A fault came where none can be taken. Only a reset, or the NMI, gets the processor out.
    locked: bool,
    calls: bool,
    resumed: bool,
    clocks: u32,
    known: Vec<(u32, Op)>,
    restart: Option<Cause>,

    /// The processor's clocks since the power came.
    pub time: u64,
    /// Each start, and the time of it.
    pub starts: Vec<(u64, Cause)>,
    /// Why the model stopped, if it did.
    pub halt: Option<String>,
    /// A fault that a check plants: every instruction of the first kind acts as one of the second. Never set in use.
    pub planted: Option<(Kind, Kind)>,
}

impl Chip {
    pub fn new(facts: Facts) -> Chip {
        let mut memories = Vec::new();
        let mut windows = Vec::new();
        for region in facts.memories.iter() {
            for &base in region.bases.iter() {
                windows.push(Window { base, size: region.size, memory: memories.len() });
            }
            let empty = if region.fixed { 0xFF } else { 0 };
            memories.push(Memory { bytes: vec![empty; region.size as usize], fixed: region.fixed, ran: false });
        }
        let mut chip = Chip {
            nvic: Nvic::new(facts.processor.clone()),
            parts: parts(&facts),
            facts,
            memories,
            windows,
            r: [0; 16],
            other: 0,
            on_process: false,
            unprivileged: false,
            at: 0,
            next: 0,
            running: 0,
            n: false,
            z: false,
            c: false,
            v: false,
            q: false,
            lanes: 0,
            thumb: true,
            block: 0,
            exclusive: false,
            event: false,
            sleeping: false,
            awaits_event: false,
            locked: false,
            calls: false,
            resumed: false,
            clocks: 0,
            known: vec![(0, FRESH); 4096],
            restart: None,
            time: 0,
            starts: Vec::new(),
            halt: None,
            planted: None,
        };
        chip.start(Cause::Power);
        chip
    }

    /// Puts bytes into a memory from outside, as a programmer does. False if they don't fit.
    pub fn program(&mut self, at: u32, bytes: &[u8]) -> bool {
        let Some((memory, from)) = self.find(at, bytes.len() as u32) else { return false };
        for (k, &byte) in bytes.iter().enumerate() {
            self.memories[memory].bytes[from + k] = byte;
        }
        self.known = vec![(0, FRESH); 4096];
        true
    }

    /// Takes the power away and gives it back. The memories that forget are cleared.
    pub fn power_up(&mut self) {
        for memory in self.memories.iter_mut() {
            if !memory.fixed {
                let size = memory.bytes.len();
                memory.bytes = vec![0; size];
            }
        }
        self.time = 0;
        self.starts.clear();
        self.halt = None;
        self.start(Cause::Power);
    }

    fn start(&mut self, cause: Cause) {
        self.starts.push((self.time, cause));
        self.parts = parts(&self.facts);
        self.nvic.reset();
        self.r = [0; 16];
        self.r[14] = u32::MAX;
        self.other = 0;
        self.on_process = false;
        self.unprivileged = false;
        self.running = 0;
        self.n = false;
        self.z = false;
        self.c = false;
        self.v = false;
        self.q = false;
        self.lanes = 0;
        self.block = 0;
        self.exclusive = false;
        self.event = false;
        self.sleeping = false;
        self.awaits_event = false;
        self.locked = false;
        self.calls = false;
        self.resumed = false;
        self.known = vec![(0, FRESH); 4096];
        self.restart = None;
        self.r[13] = self.peek(0, 4).unwrap_or(0) & !3;
        let first = self.peek(4, 4).unwrap_or(0);
        self.at = first & !1;
        self.thumb = first & 1 == 1;
    }

    /// Runs for at least so many clocks, or until the model stops.
    pub fn run(&mut self, clocks: u64) {
        let end = self.time + clocks;
        while self.time < end && self.halt.is_none() {
            self.step();
        }
    }

    /// One instruction, or one turn aside, and the time that it takes for every part.
    pub fn step(&mut self) {
        let clocks = self.turn();
        self.time += clocks as u64;
        self.nvic.advance(clocks);
        let hertz = self.facts.hertz;
        for k in 0..self.parts.len() {
            let bites = match &mut self.parts[k] {
                Part::Independent(part) => part.advance(clocks, hertz),
                Part::Requests(part) => part.advance(clocks, hertz),
            };
            if bites {
                self.restart = Some(Cause::Part(k));
            }
            self.wire(k);
        }
        if let Some(cause) = self.restart {
            self.start(cause);
        }
    }

    /// Carries a part's interrupt line to the interrupt controller.
    fn wire(&mut self, k: usize) {
        if let Some(interrupt) = self.facts.parts[k].interrupt {
            let up = match &self.parts[k] {
                Part::Independent(_) => false,
                Part::Requests(part) => part.asks(),
            };
            self.nvic.signal(interrupt, up);
        }
    }

    /// Raises or drops an interrupt line from outside, as a part that this model doesn't have would.
    pub fn signal(&mut self, interrupt: u32, up: bool) {
        self.nvic.signal(interrupt, up);
    }

    pub fn register(&self, k: usize) -> u32 {
        if k == 15 { self.at } else { self.r[k & 15] }
    }

    /// Plants faults in the protection unit, for a check. Never used otherwise.
    pub fn spoil_protection(&mut self, flaws: &[Flaw]) {
        for &flaw in flaws {
            self.nvic.protection.flaws |= 1 << flaw as u32;
        }
    }

    /// Whether the processor has locked up after a fault inside a hard fault.
    pub fn locked(&self) -> bool {
        self.locked
    }

    pub(crate) fn stop(&mut self, why: String) {
        if self.halt.is_none() {
            self.halt = Some(why);
        }
    }

    fn find(&self, at: u32, size: u32) -> Option<(usize, usize)> {
        for window in self.windows.iter() {
            let from = at.wrapping_sub(window.base);
            if from < window.size && window.size - from >= size {
                return Some((window.memory, from as usize));
            }
        }
        None
    }

    /// Looks at a memory without doing anything. `None` where there is none.
    pub fn peek(&self, at: u32, size: u32) -> Option<u32> {
        let (memory, from) = self.find(at, size)?;
        let bytes = &self.memories[memory].bytes;
        let mut value = 0;
        for k in 0..size as usize {
            value |= (bytes[from + k] as u32) << (8 * k);
        }
        Some(value)
    }

    /// A copy of a stretch of memory.
    pub fn copy(&self, at: u32, size: u32) -> Option<Vec<u8>> {
        let (memory, from) = self.find(at, size)?;
        Some(self.memories[memory].bytes[from..from + size as usize].to_vec())
    }

    /// The halfword of an instruction.
    pub(crate) fn code(&mut self, at: u32) -> Option<u32> {
        let (memory, _) = self.find(at, 2)?;
        self.memories[memory].ran = true;
        self.peek(at, 2)
    }

    fn part_at(&self, at: u32) -> Option<(usize, u32)> {
        for (k, part) in self.facts.parts.iter().enumerate() {
            let offset = at.wrapping_sub(part.base);
            if offset < part.size {
                return Some((k, offset));
            }
        }
        None
    }

    /// The bit that an address of the bit band stands for: the byte's address, and the bit.
    fn banded(&self, at: u32) -> Option<(u32, u32)> {
        if self.facts.bit_band && (at >> 25 == 0x11 || at >> 25 == 0x21) {
            let far = at & 0x01FF_FFFF;
            return Some(((at & 0xF000_0000) + (far >> 5), far >> 2 & 7));
        }
        None
    }

    /// What the protection unit says of an access at one address.
    pub(crate) fn right(&self, at: u32, access: Access, privileged: bool) -> Right {
        if !self.nvic.protection.is_on() || at >> 20 == 0xE00 {
            return Right::Map;
        }
        self.nvic.protection.look(at, access, privileged, self.nvic.running() < 0)
    }

    /// Asks the protection unit about each byte of an access. `Ok` says how many may go ahead before it refuses one.
    fn reach(&mut self, at: u32, size: u32, access: Access, privileged: bool) -> Result<u32, Trap> {
        if let Some((byte, _)) = self.banded(at) {
            let here = self.right(at, access, privileged) == Right::Refused;
            if here != (self.right(byte, access, privileged) == Right::Refused) {
                self.stop(format!("an access at {:#010x}: the protection unit allows the bit or its alias, not both", at));
                return Err(Trap::Halted);
            }
        }
        if at & (size - 1) == 0 || self.nvic.protection.has(Flaw::FirstByteOnly) {
            // No region is smaller than an aligned access.
            return Ok(if self.right(at, access, privileged) == Right::Refused { 0 } else { size });
        }
        let mut reach = 0;
        let mut device = false;
        while reach < size {
            match self.right(at.wrapping_add(reach), access, privileged) {
                Right::Refused => break,
                right => device |= right == Right::Device,
            }
            reach += 1;
        }
        if device {
            self.stop(format!("an access of {} bytes at {:#010x}, in a region that the program calls a device", size, at));
            return Err(Trap::Halted);
        }
        Ok(reach)
    }

    /// Loads for the program: the protection unit has its say first.
    pub(crate) fn load(&mut self, at: u32, size: u32, privileged: bool) -> Result<u32, Trap> {
        if self.nvic.protection.is_on() {
            let reach = self.reach(at, size, Access::Load, privileged)?;
            if reach < size {
                return Err(Trap::Refused(at.wrapping_add(reach)));
            }
        }
        self.bring(at, size, privileged)
    }

    /// Stores for the program. If the protection unit refuses a later byte, the ones before it are stored.
    pub(crate) fn store(&mut self, at: u32, size: u32, value: u32, privileged: bool) -> Result<(), Trap> {
        if self.nvic.protection.is_on() {
            let reach = self.reach(at, size, Access::Store, privileged)?;
            if reach < size {
                for k in 0..reach {
                    self.keep(at.wrapping_add(k), 1, value >> (8 * k) & 0xFF, privileged)?;
                }
                return Err(Trap::Refused(at.wrapping_add(reach)));
            }
        }
        self.keep(at, size, value, privileged)
    }

    /// Whether an access has to be taken apart, because it starts in one memory and ends in the next.
    fn straddles(&self, at: u32, size: u32) -> bool {
        at & (size - 1) != 0 && at >> 29 != 2 && at >> 29 != 7
    }

    /// Loads without asking the protection unit, as the processor does for a vector.
    pub(crate) fn bring(&mut self, at: u32, size: u32, privileged: bool) -> Result<u32, Trap> {
        if let Some(value) = self.peek(at, size) {
            return Ok(value);
        }
        if at >> 29 == 7 {
            if at & (size - 1) != 0 {
                return Err(Trap::Unaligned);
            }
            if !privileged {
                return Err(Trap::Bus(at));
            }
            let read = if at >> 12 == 0xE000E { self.nvic.read(at & 0xFFC, self.running) } else { None };
            return match read {
                Some(value) => Ok(value >> (8 * (at & 3)) & (u32::MAX >> (32 - 8 * size))),
                None => {
                    self.stop(format!("a load from {:#010x}: the model has no such register of the processor", at));
                    Err(Trap::Halted)
                }
            };
        }
        if let Some((byte, bit)) = self.banded(at) {
            return Ok(self.bring(byte, 1, privileged)? >> bit & 1);
        }
        if self.straddles(at, size) {
            let mut value = 0;
            for k in 0..size {
                value |= self.bring(at.wrapping_add(k), 1, privileged)? << (8 * k);
            }
            return Ok(value);
        }
        if at >> 29 != 2 {
            return Err(Trap::Bus(at));
        }
        if at & (size - 1) != 0 {
            return Err(Trap::Unaligned);
        }
        if let Some((k, offset)) = self.part_at(at) {
            let read = match &self.parts[k] {
                Part::Independent(part) => part.read(offset & !3),
                Part::Requests(part) => part.read(offset & !3),
            };
            if let Some(value) = read {
                return Ok(value >> (8 * (at & 3)) & (u32::MAX >> (32 - 8 * size)));
            }
        }
        self.stop(format!("a load from {:#010x}: the chip's file lists no part with a register there", at));
        Err(Trap::Halted)
    }

    fn keep(&mut self, at: u32, size: u32, value: u32, privileged: bool) -> Result<(), Trap> {
        if let Some((memory, from)) = self.find(at, size) {
            if self.memories[memory].fixed {
                self.stop(format!("a store to {:#010x}, which only the flash's controller may change", at));
                return Err(Trap::Halted);
            }
            for k in 0..size as usize {
                self.memories[memory].bytes[from + k] = (value >> (8 * k)) as u8;
            }
            if self.memories[memory].ran {
                self.forget(memory, from as u32, size);
            }
            return Ok(());
        }
        if at >> 29 == 7 {
            if at & (size - 1) != 0 {
                return Err(Trap::Unaligned);
            }
            let trigger = at == 0xE000_EF00 && self.nvic.configuration & 2 != 0;
            if !privileged && !trigger {
                return Err(Trap::Bus(at));
            }
            let up = 8 * (at & 3);
            let asked = if at >> 12 == 0xE000E {
                self.nvic.write(at & 0xFFC, value << up, (u32::MAX >> (32 - 8 * size)) << up)
            } else {
                Asked::Missing("no such register in the model")
            };
            return match asked {
                Asked::Nothing => Ok(()),
                Asked::Reset => {
                    self.restart = Some(Cause::Program);
                    Ok(())
                }
                Asked::Missing(why) => {
                    self.stop(format!("a store to {:#010x}: {}", at, why));
                    Err(Trap::Halted)
                }
            };
        }
        if let Some((byte, bit)) = self.banded(at) {
            let old = self.bring(byte, 1, privileged)?;
            return self.keep(byte, 1, old & !(1 << bit) | (value & 1) << bit, privileged);
        }
        if self.straddles(at, size) {
            for k in 0..size {
                self.keep(at.wrapping_add(k), 1, value >> (8 * k) & 0xFF, privileged)?;
            }
            return Ok(());
        }
        if at >> 29 != 2 {
            return Err(Trap::Bus(at));
        }
        if at & (size - 1) != 0 {
            return Err(Trap::Unaligned);
        }
        if let Some((k, offset)) = self.part_at(at) {
            let wrote = match &mut self.parts[k] {
                Part::Independent(part) => part.write(offset & !3, value),
                Part::Requests(part) => part.write(offset & !3, value),
            };
            if let Some(bites) = wrote {
                if bites {
                    self.restart = Some(Cause::Part(k));
                }
                self.wire(k);
                return Ok(());
            }
        }
        self.stop(format!("a store to {:#010x}: the chip's file lists no part with a register there", at));
        Err(Trap::Halted)
    }

    /// Drops the instructions that a store may have changed, at each address where the memory answers.
    fn forget(&mut self, memory: usize, from: u32, size: u32) {
        for k in 0..self.windows.len() {
            let window = self.windows[k];
            if window.memory != memory {
                continue;
            }
            // An instruction of two halfwords may start one before.
            let first = window.base.wrapping_add(from).wrapping_sub(2) & !1;
            for j in 0..size / 2 + 2 {
                let at = first.wrapping_add(2 * j);
                let slot = (at >> 1 & 4095) as usize;
                if self.known[slot].0 == at | 1 {
                    self.known[slot].0 = 0;
                }
            }
        }
    }
}

fn parts(facts: &Facts) -> Vec<Part> {
    let mut made = Vec::new();
    for part in facts.parts.iter() {
        made.push(match part.kind {
            PartKind::Independent(slow) => Part::Independent(Independent::new(slow)),
            PartKind::Requests(slow) => Part::Requests(Requests::new(slow)),
        });
    }
    made
}
