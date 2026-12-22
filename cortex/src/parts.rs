//! The parts around the processor: how they are made, when each of them does something by itself, what they tell one
//! another, and how the program reaches them.
//!
//! Nothing here runs in every clock. Each part says when it next does something that another one would see, and
//! `Chip::catch_up` lets these things happen in the order of their times. A part is brought up to the time before the
//! program reads or writes it.

use crate::amplifier::Amplifier;
use crate::board::{Board, Pin, Source};
use crate::clocks::{After, Clocks, Gate, Supply};
use crate::converter::{Ask, Converters, Input, Moment};
use crate::cpu::Trap;
use crate::facts::{Facts, PartKind};
use crate::flaws::PartFlaw;
use crate::flash::{Flash, Stored};
use crate::nvic;
use crate::pins::{Mode, Port};
use crate::timer::Timer;
use crate::watchdog::{Independent, Requests};
use crate::{Cause, Chip};

pub(crate) enum Part {
    Independent(Independent),
    Requests(Requests),
    Clocks(Clocks),
    Supply(Supply),
    Flash(Flash),
    Port(Port),
    Timer(Timer),
    Converters(Converters),
    Amplifier(Amplifier),
}

const NEVER: u64 = u64::MAX;

/// The parts as they are when the power comes.
pub(crate) fn fresh(facts: &Facts, board: &Board) -> Vec<Part> {
    let mut made = Vec::new();
    for part in facts.parts.iter() {
        made.push(match &part.kind {
            PartKind::Independent(slow) => Part::Independent(Independent::new(*slow)),
            PartKind::Requests(slow) => Part::Requests(Requests::new(*slow)),
            PartKind::Clocks(clocks) => Part::Clocks(Clocks::new(*clocks, board.crystal)),
            PartKind::Supply => Part::Supply(Supply::new()),
            PartKind::Flash(flash) => Part::Flash(Flash::new(flash.clone())),
            PartKind::Port(port) => Part::Port(Port::new(*port)),
            PartKind::Timer(timer) => Part::Timer(Timer::new(*timer)),
            PartKind::Converters(converters) => Part::Converters(Converters::new(converters.clone())),
            PartKind::Amplifier(amplifier) => Part::Amplifier(Amplifier::new(amplifier.clone())),
        });
    }
    made
}

impl Chip {
    /// The parts after a reset. A few keep something of what was before.
    pub(crate) fn restart_parts(&mut self, cause: Cause) {
        let mut parts = fresh(&self.facts, &self.board);
        // What a check bent stays bent.
        for (new, old) in parts.iter_mut().zip(self.parts.iter()) {
            match (new, old) {
                (Part::Timer(new), Part::Timer(old)) => new.flaws = old.flaws,
                (Part::Converters(new), Part::Converters(old)) => new.flaws = old.flaws,
                (Part::Port(new), Part::Port(old)) => new.flaws = old.flaws,
                _ => {}
            }
        }
        if cause != Cause::Power {
            let after = if cause == Cause::Program { After::Program } else { After::Watchdog };
            for (new, old) in parts.iter_mut().zip(self.parts.iter()) {
                match (new, old) {
                    (Part::Clocks(new), Part::Clocks(old)) => *new = old.restarted(after),
                    (Part::Supply(new), Part::Supply(old)) => *new = old.restarted(),
                    (Part::Flash(new), Part::Flash(old)) => *new = old.restarted(),
                    _ => {}
                }
            }
        }
        self.parts = parts;
        self.seen = vec![self.time; self.parts.len()];
        self.epoch = (self.time, self.seconds());
        self.hertz = self.facts.hertz;
        self.soon = self.time;
    }

    /// The time since the power came, in seconds.
    pub fn seconds(&self) -> f64 {
        self.seconds_at(self.time)
    }

    fn seconds_at(&self, clock: u64) -> f64 {
        self.epoch.1 + (clock - self.epoch.0) as f64 / self.hertz as f64
    }

    /// The first clock at or after a time in seconds.
    fn clock_at(&self, seconds: f64) -> u64 {
        if seconds == f64::INFINITY {
            return NEVER;
        }
        let clocks = ((seconds - self.epoch.1) * self.hertz as f64 - 1e-6).ceil();
        self.epoch.0 + if clocks > 0.0 { clocks as u64 } else { 0 }
    }

    /// The processor's rate now, in hertz.
    pub fn hertz(&self) -> u64 {
        self.hertz
    }

    /// Runs up to a time in seconds, or until the model stops.
    pub fn run_until(&mut self, seconds: f64) {
        while self.halt.is_none() && self.seconds() < seconds {
            self.step();
        }
    }

    pub(crate) fn clocks_part(&self) -> Option<&Clocks> {
        self.parts.iter().find_map(|part| if let Part::Clocks(clocks) = part { Some(clocks) } else { None })
    }

    /// When a part next does something by itself.
    fn due(&self, k: usize) -> u64 {
        let after = |left: Option<u64>| left.map_or(NEVER, |clocks| self.seen[k] + clocks);
        match &self.parts[k] {
            Part::Independent(part) => after(part.due(self.hertz)),
            Part::Requests(part) => after(part.due(self.hertz)),
            Part::Clocks(part) => self.clock_at(part.due()),
            Part::Timer(part) => part.due(),
            Part::Converters(part) => part.due().0,
            _ => NEVER,
        }
    }

    /// Lets everything happen that is due by now, the earliest first.
    pub(crate) fn catch_up(&mut self) {
        while self.halt.is_none() && self.restart.is_none() {
            let mut first = (NEVER, 0);
            for k in 0..self.parts.len() {
                let due = self.due(k);
                if due < first.0 {
                    first = (due, k);
                }
            }
            if first.0 > self.time {
                self.soon = first.0;
                return;
            }
            self.bring_to(first.1, first.0);
            if let Err(why) = self.happen(first.1, first.0) {
                self.stop(why);
            }
        }
    }

    /// Brings a part that counts for itself up to a time.
    fn bring_to(&mut self, k: usize, clock: u64) {
        let hertz = self.hertz;
        let clocks = clock - self.seen[k].min(clock);
        let bites = match &mut self.parts[k] {
            Part::Independent(part) => part.advance(clocks, hertz),
            Part::Requests(part) => part.advance(clocks, hertz),
            Part::Timer(part) => {
                // Whoever listens to it is told in `happen`.
                if part.due() > clock {
                    part.advance(clock);
                }
                false
            }
            _ => false,
        };
        self.seen[k] = clock;
        if bites {
            self.restart = Some(Cause::Part(k));
        }
        self.wire(k);
    }

    /// The thing that a part does at this time.
    fn happen(&mut self, k: usize, clock: u64) -> Result<(), String> {
        let seconds = self.seconds_at(clock);
        match &mut self.parts[k] {
            Part::Clocks(part) => {
                part.settle(seconds)?;
                self.retune(clock)?;
            }
            Part::Timer(part) => {
                let told = part.advance(clock);
                if told > 0 {
                    self.tell(k, clock)?;
                }
            }
            Part::Converters(part) => {
                let unit = part.due().1;
                let ask = part.turn(unit)?;
                self.answer(k, unit, ask, seconds)?;
            }
            _ => {}
        }
        self.wire(k);
        Ok(())
    }

    /// A timer tells the converters something.
    fn tell(&mut self, timer: usize, clock: u64) -> Result<(), String> {
        for part in self.parts.iter_mut() {
            if let Part::Converters(converters) = part {
                converters.trigger(timer, clock)?;
            }
        }
        Ok(())
    }

    /// Gives a converter what it asks of the pins.
    fn answer(&mut self, k: usize, unit: usize, ask: Ask, seconds: f64) -> Result<(), String> {
        let Part::Converters(part) = &self.parts[k] else { return Ok(()) };
        let (channel, held) = match ask {
            Ask::Nothing => return Ok(()),
            Ask::Join(channel, held) => (channel, Some(held)),
            Ask::Volts(channel) => (channel, None),
        };
        let (input, hold) = (part.input(unit, channel)?, part.facts.hold);
        let volts = match input {
            Input::Pin(pin) => {
                let node = &mut self.nodes[pin.index()];
                if let Some(held) = held {
                    node.follow(seconds);
                    node.join(held, hold);
                } else {
                    node.follow(seconds);
                    node.leave(hold);
                }
                node.volts()
            }
            Input::Amplifier(amplifier) => {
                let Part::Amplifier(amplifier) = &self.parts[amplifier] else {
                    return Err(String::from("a converter's input is no amplifier"));
                };
                let (pin, gain) = amplifier.path()?;
                let node = &mut self.nodes[pin.index()];
                node.follow(seconds);
                (node.volts() * gain).clamp(0.0, self.board.reference)
            }
        };
        if held.is_none() {
            if self.board.reference <= 0.0 {
                return Err(String::from("a converter runs, and the board gives it no reference"));
            }
            if let Part::Converters(part) = &mut self.parts[k] {
                part.sampled(unit, volts, self.board.reference);
            }
        }
        Ok(())
    }

    /// Takes up a new rate of the processor's clock, and looks whether everything can keep up with it.
    fn retune(&mut self, clock: u64) -> Result<(), String> {
        let Some(clocks) = self.clocks_part() else { return Ok(()) };
        let (hertz, system, alarm) = (clocks.hertz(), clocks.system(), clocks.alarm());
        let ratios = [clocks.timer_ratio(1), clocks.timer_ratio(2)];
        if alarm {
            self.nvic.pend(nvic::NMI);
        }
        if hertz != self.hertz {
            for k in 0..self.parts.len() {
                self.bring_to(k, clock);
            }
            let old = self.hertz;
            for part in self.parts.iter_mut() {
                match part {
                    Part::Independent(part) => part.rescale(old, hertz),
                    Part::Requests(part) => part.rescale(old, hertz),
                    _ => {}
                }
            }
            self.epoch = (clock, self.seconds_at(clock));
            self.hertz = hertz;
        }
        for k in 0..self.parts.len() {
            if let Part::Timer(timer) = &self.parts[k] {
                let ratio = ratios[(timer.facts.bus == 2) as usize];
                if ratio != timer.ratio {
                    self.bring_to(k, clock);
                    if let Part::Timer(timer) = &mut self.parts[k] {
                        timer.ratio = ratio;
                    }
                }
            }
        }
        self.keeps_up(system, hertz)
    }

    /// Whether the flash, at its waits and this voltage, can feed the processor.
    fn keeps_up(&self, system: u64, hertz: u64) -> Result<(), String> {
        let power = self.parts.iter().find_map(|part| if let Part::Supply(part) = part { Some(part.power()) } else { None });
        for part in self.parts.iter() {
            if let (Part::Flash(flash), Some(power)) = (part, power) {
                if let Some(why) = flash.too_fast(system, hertz, power) {
                    return Err(why);
                }
            }
        }
        Ok(())
    }

    /// Carries a part's interrupt lines to the interrupt controller.
    pub(crate) fn wire(&mut self, k: usize) {
        let (up, second) = match &self.parts[k] {
            Part::Requests(part) => (part.asks(), None),
            Part::Timer(part) => {
                let (updates, compares) = part.asks();
                match part.facts.compare_interrupt {
                    Some(other) => (updates, Some((other, compares))),
                    None => (updates || compares, None),
                }
            }
            Part::Converters(part) => (part.asks(), None),
            _ => return,
        };
        if let Some(interrupt) = self.facts.parts[k].interrupt {
            self.nvic.signal(interrupt, up);
        }
        if let Some((interrupt, up)) = second {
            self.nvic.signal(interrupt, up);
        }
    }

    /// The part that has an address, if its clock runs.
    fn part_at(&mut self, at: u32, what: &str) -> Result<(usize, u32), Trap> {
        let found = self.facts.parts.iter().position(|part| at.wrapping_sub(part.base) < part.size);
        let Some(k) = found else {
            self.stop(format!("{} {:#010x}: the chip's file lists no part with a register there", what, at));
            return Err(Trap::Halted);
        };
        let part = &self.facts.parts[k];
        let gate = match (part.gate, self.clocks_part()) {
            (Some(gate), Some(clocks)) => clocks.gate(gate, self.time),
            _ => Gate::Open,
        };
        if gate != Gate::Open {
            let why = if gate == Gate::Shut { "whose clock is off" } else { "less than two clocks after its clock came on" };
            self.stop(format!("{} {:#010x}: a register of '{}', {}", what, at, self.facts.parts[k].id, why));
            return Err(Trap::Halted);
        }
        Ok((k, at - part.base))
    }

    /// The program loads from a part. The address is aligned.
    pub(crate) fn read_part(&mut self, at: u32, size: u32) -> Result<u32, Trap> {
        self.catch_up();
        let (k, offset) = self.part_at(at, "a load from")?;
        self.bring_to(k, self.time);
        let offset = offset & !3;
        let levels = match &self.parts[k] {
            Part::Port(port) if offset == 0x10 => self.levels(port.facts.letter),
            _ => 0,
        };
        let seconds = self.seconds();
        let read = match &mut self.parts[k] {
            Part::Independent(part) => part.read(offset),
            Part::Requests(part) => part.read(offset),
            Part::Clocks(part) => part.read(offset),
            Part::Supply(part) => part.read(offset),
            Part::Flash(part) => part.read(offset, seconds),
            Part::Port(part) => part.read(offset, levels),
            Part::Timer(part) => part.read(offset),
            Part::Converters(part) => part.read(offset),
            Part::Amplifier(part) => part.read(offset),
        };
        self.wire(k);
        match read {
            Some(value) => Ok(value >> (8 * (at & 3)) & (u32::MAX >> (32 - 8 * size))),
            None => {
                let id = &self.facts.parts[k].id;
                self.stop(format!("a load from {:#010x}: the model's '{}' has no such register", at, id));
                Err(Trap::Halted)
            }
        }
    }

    /// The program stores into a part. The address is aligned.
    pub(crate) fn write_part(&mut self, at: u32, size: u32, value: u32) -> Result<(), Trap> {
        self.catch_up();
        let (k, offset) = self.part_at(at, "a store to")?;
        self.bring_to(k, self.time);
        match self.write_register(k, offset, size, value) {
            Ok(true) => {}
            Ok(false) => return Err(Trap::Bus(at)),
            Err(why) => {
                self.stop(format!("a store of {:#x} to {:#010x}, in '{}': {}", value, at, self.facts.parts[k].id, why));
                return Err(Trap::Halted);
            }
        }
        self.wire(k);
        // What is due next may have changed.
        self.soon = self.time;
        Ok(())
    }

    /// Writes a part's register. `Ok(false)` is a bus fault.
    fn write_register(&mut self, k: usize, offset: u32, size: u32, value: u32) -> Result<bool, String> {
        let moment = Moment { clock: self.time, seconds: self.seconds(), hertz: self.hertz };
        let up = 8 * (offset & 3);
        let lanes = (u32::MAX >> (32 - 8 * size)) << up;
        let offset = offset & !3;
        let plain = size == 4 || up == 0 && size == 2 && matches!(self.parts[k], Part::Timer(_));
        let any = matches!(self.parts[k], Part::Independent(_) | Part::Requests(_) | Part::Port(_));
        if !plain && !any {
            return Err(String::from("the model only takes whole words here"));
        }
        let none = || String::from("the model has no such register");
        match &mut self.parts[k] {
            Part::Independent(part) => {
                if part.write(offset, value).ok_or_else(none)? {
                    self.restart = Some(Cause::Part(k));
                }
            }
            Part::Requests(part) => {
                if part.write(offset, value).ok_or_else(none)? {
                    self.restart = Some(Cause::Part(k));
                }
            }
            Part::Clocks(part) => {
                part.write(offset, value, moment.seconds, moment.clock)?;
                self.retune(moment.clock)?;
                self.gates_hold()?;
            }
            Part::Supply(part) => {
                part.write(offset, value)?;
                self.retune(moment.clock)?;
            }
            Part::Flash(part) => {
                let right = part.write(offset, value)?;
                self.retune(moment.clock)?;
                return Ok(right);
            }
            Part::Port(part) => {
                if !part.write(offset, value << up, lanes) {
                    return Err(none());
                }
            }
            Part::Timer(part) => {
                if part.write(offset, value, moment.clock)? {
                    self.tell(k, moment.clock)?;
                }
            }
            Part::Converters(part) => part.write(offset, value, moment)?,
            Part::Amplifier(part) => part.write(offset, value)?,
        }
        Ok(true)
    }

    /// Whether no part that runs has lost its clock.
    fn gates_hold(&self) -> Result<(), String> {
        let Some(clocks) = self.clocks_part() else { return Ok(()) };
        for (facts, part) in self.facts.parts.iter().zip(self.parts.iter()) {
            let runs = match part {
                Part::Timer(part) => part.runs(),
                Part::Converters(part) => part.is_busy(),
                _ => false,
            };
            if runs && facts.gate.is_some_and(|gate| clocks.gate(gate, self.time) == Gate::Shut) {
                return Err(format!("the clock of '{}' was switched off while it runs", facts.id));
            }
        }
        Ok(())
    }

    /// The program stores into a memory that only the flash's controller may change.
    pub(crate) fn store_fixed(&mut self, at: u32, memory: usize, from: u32, size: u32, value: u32) -> Result<(), Trap> {
        let first = (from & !7) as usize;
        let bytes = &self.memories[memory].bytes;
        let old = (0..8).fold(0, |old, k| old | (bytes[first + k] as u64) << (8 * k));
        let stalls = self.find(self.at, 2).is_some_and(|(code, _)| self.memories[code].fixed);
        let (seconds, hertz) = (self.seconds(), self.hertz);
        let flash = self.parts.iter_mut().find_map(|part| match part {
            Part::Flash(flash) if flash.writes(memory) => Some(flash),
            _ => None,
        });
        let Some(flash) = flash else {
            self.stop(format!("a store to {:#010x}, which only the flash's controller may change", at));
            return Err(Trap::Halted);
        };
        if let Stored::Write(place, whole) = flash.store(memory, from, size, value, old, seconds) {
            if stalls {
                // The program itself comes from the flash, so the processor stands until the flash is done.
                self.clocks += (flash.takes() * hertz as f64).ceil() as u32;
            }
            for k in 0..8 {
                self.memories[memory].bytes[place as usize + k] = (whole >> (8 * k)) as u8;
            }
            self.forget(memory, place, 8);
        }
        Ok(())
    }

    // What stands outside the chip.

    /// Something outside drives a pin from now on.
    pub fn drive(&mut self, pin: Pin, source: Source) {
        self.catch_up();
        let now = self.seconds();
        self.nodes[pin.index()].drive(source, now);
    }

    /// A wire holds a pin at a level, or lets it go.
    pub fn hold(&mut self, pin: Pin, level: Option<bool>) {
        self.nodes[pin.index()].held = level;
    }

    /// The level at a pin now.
    pub fn level(&mut self, pin: Pin) -> bool {
        self.catch_up();
        for k in 0..self.parts.len() {
            if let Part::Timer(_) = self.parts[k] {
                self.bring_to(k, self.time);
            }
        }
        self.levels(pin.letter) >> pin.number & 1 == 1
    }

    /// The levels at a port's pins. A pin that nothing drives and nothing pulls reads as low.
    fn levels(&mut self, letter: u8) -> u32 {
        for wire in 0..self.facts.wires.len() {
            let (pin, _, timer, _) = self.facts.wires[wire];
            if pin.letter == letter {
                self.bring_to(timer, self.time);
            }
        }
        let now = self.seconds();
        let mut levels = 0;
        for number in 0..16u8 {
            let pin = Pin { letter, number };
            let port = self.parts.iter().find_map(|part| match part {
                Part::Port(port) if port.facts.letter == letter => Some(port),
                _ => None,
            });
            let Some(port) = port else { return 0 };
            let mode = port.mode(number as u32);
            let pull = port.pull(number as u32);
            let mut drives = match mode {
                // An analog pin has no digital input.
                Mode::Analog => continue,
                Mode::Input => None,
                Mode::Output(level) => Some(level),
                Mode::Lent(role) => self.facts.wires.iter().find(|wire| wire.0 == pin && wire.1 == role).and_then(|wire| {
                    if let Part::Timer(timer) = &self.parts[wire.2] { timer.output(wire.3) } else { None }
                }),
            };
            if port.is_open(number as u32) && drives == Some(true) {
                drives = None;
            }
            let node = &mut self.nodes[pin.index()];
            node.follow(now);
            let outside = node.held.or(if node.is_driven() { Some(node.volts() > self.board.reference / 2.0) } else { None });
            if drives.or(outside).or(pull).unwrap_or(false) {
                levels |= 1 << number;
            }
        }
        levels
    }

    /// The crystal on the board stops.
    pub fn crack(&mut self) {
        self.catch_up();
        let done = self.parts.iter_mut().find_map(|part| {
            if let Part::Clocks(clocks) = part { Some(clocks.crack()) } else { None }
        });
        if let Some(Err(why)) = done {
            self.stop(why);
        } else if let Err(why) = self.retune(self.time) {
            self.stop(why);
        }
        self.soon = self.time;
    }

    /// Sets the flash's options as a factory does, for the next start.
    pub fn set_options(&mut self, options: [u32; 4]) {
        for part in self.parts.iter_mut() {
            if let Part::Flash(flash) = part {
                flash.set_options(options);
            }
        }
    }

    /// The handler of the NMI has ended. A crystal that is still reported as failed asks for it again.
    pub(crate) fn ask_again(&mut self) {
        if self.clocks_part().is_some_and(|clocks| clocks.alarm()) {
            self.nvic.pend(nvic::NMI);
        }
    }

    /// Bends the parts on purpose, for a check. Never used otherwise.
    pub fn spoil_parts(&mut self, spoils: &[PartFlaw]) {
        for part in self.parts.iter_mut() {
            let flaws = match part {
                Part::Timer(part) => &mut part.flaws,
                Part::Converters(part) => &mut part.flaws,
                Part::Port(part) => &mut part.flaws,
                _ => continue,
            };
            for &flaw in spoils {
                *flaws = flaws.with(flaw);
            }
        }
    }
}
