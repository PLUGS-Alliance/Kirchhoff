//! Draws scenes for the parts around the processor, ports, timers and converters, as tables of small jobs for the
//! program `programs/parts.s`, and compares what two runs of a table wrote down.
//!
//! What a chip has comes from its file. Where Renode can't answer, a scene leaves it out, and the tests of the crate
//! cortex hold it: pins that only pull down, a pin lent to a part that gives it nothing, a flag of a compare without its
//! interrupt, repetitions, values that wait for the end of a period in a compare, turned outputs, starts by a timer,
//! many samples for one value, fewer bits, how long a conversion takes, and injected channels above 15.

use crate::random::Random;
use crate::station::Station;
use cortex::board::Pin;
use cortex::converter::Input;
use cortex::facts::{Facts, PartFacts, PartKind};

/// What a word of the log is, and so how far apart two of them may be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// A register's bits.
    Bits,
    /// Clocks since the mark. It can't be before so many, even in a timer whose period is one count short.
    Clocks(u32),
    /// A timer's count, which takes so many clocks.
    Count(u32),
    /// A converter's code.
    Code,
}

pub struct Scene {
    pub kind: String,
    /// The figures that were drawn for it.
    pub what: String,
    pub logs: Vec<(&'static str, Kind)>,
}

/// A table for one run of the program.
pub struct Script {
    pub table: Vec<u8>,
    pub scenes: Vec<Scene>,
    /// About how many clocks it takes.
    pub clocks: u64,
    /// Whether voltages stand at the converters' pins.
    pub fed: bool,
}

const STORE: u32 = 1;
const STORE_HALF: u32 = 2;
const LOAD: u32 = 3;
const MARK: u32 = 4;
const DELAY: u32 = 5;
const TIME: u32 = 6;
const MEET: u32 = 7;

/// Registers of the interrupt controller: what waits, and the one that takes it back.
const PENDING: u32 = 0xE000_E200;
const NOT_PENDING: u32 = 0xE000_E280;

struct Rows {
    table: Vec<u8>,
    scenes: Vec<Scene>,
    clocks: u64,
}

/// The most that one scene adds to a table, in bytes, and to a log, in words.
const LONGEST: (usize, usize) = (16 * 80, 48);

impl Rows {
    /// Whether three more scenes have room.
    fn fits(&self, room: (u32, u32)) -> bool {
        let logged: usize = self.scenes.iter().map(|scene| scene.logs.len()).sum();
        self.table.len() + 3 * LONGEST.0 < room.0 as usize && logged + 3 * LONGEST.1 < room.1 as usize
    }

    fn row(&mut self, job: u32, at: u32, a: u32, b: u32) {
        for word in [job, at, a, b] {
            self.table.extend_from_slice(&word.to_le_bytes());
        }
        // Every job takes some time by itself.
        self.clocks += 40;
    }

    fn scene(&mut self, kind: &str, what: String) {
        self.scenes.push(Scene { kind: String::from(kind), what, logs: Vec::new() });
    }

    fn log(&mut self, name: &'static str, kind: Kind) {
        if let Some(scene) = self.scenes.last_mut() {
            scene.logs.push((name, kind));
        }
    }

    fn store(&mut self, at: u32, value: u32) {
        self.row(STORE, at, value, 0);
    }

    fn load(&mut self, name: &'static str, kind: Kind, at: u32, mask: u32) {
        self.row(LOAD, at, mask, 0);
        self.log(name, kind);
    }

    fn mark(&mut self) {
        self.row(MARK, 0, 0, 0);
    }

    fn delay(&mut self, clocks: u32) {
        self.row(DELAY, 0, clocks, 0);
    }

    /// Waits until the bits have this value, and writes down when that was.
    fn time(&mut self, name: &'static str, at: u32, mask: u32, value: u32) {
        self.time_from(name, at, mask, value, 0);
    }

    fn time_from(&mut self, name: &'static str, at: u32, mask: u32, value: u32, floor: u32) {
        self.row(TIME, at, mask, value);
        self.log(name, Kind::Clocks(floor));
    }

    fn meet(&mut self, at: u32, mask: u32, value: u32) {
        self.row(MEET, at, mask, value);
    }

    /// Whether an interrupt waits.
    fn waits(&mut self, name: &'static str, interrupt: Option<u32>) {
        if let Some(number) = interrupt {
            self.load(name, Kind::Bits, PENDING + 4 * (number / 32), 1 << (number % 32));
        }
    }

    fn take_back(&mut self, interrupt: Option<u32>) {
        if let Some(number) = interrupt {
            self.store(NOT_PENDING + 4 * (number / 32), 1 << (number % 32));
        }
    }
}

/// The voltage at each pin that a converter can look at, in millionths of a volt, up to the reference. The seed fixes
/// them, and both simulators get the same.
pub fn volts(s: &Station, facts: &Facts) -> Vec<(Pin, u32)> {
    let mut random = Random::new(s.parts_seed ^ 0x0056_4F4C_5453);
    let top = (s.reference * 1000.0) as u32;
    let mut out: Vec<(Pin, u32)> = Vec::new();
    for part in facts.parts.iter() {
        let PartKind::Converters(converters) = &part.kind else { continue };
        for input in converters.inputs.iter().flatten() {
            if let Input::Pin(pin) = input.1 {
                if !out.iter().any(|one| one.0 == pin) {
                    // Now and then at the two ends. Whole thousandths of a volt, because Renode drops what is less.
                    let volts = match random.under(12) {
                        0 => 0,
                        1 => top,
                        _ => random.under(top + 1),
                    };
                    out.push((pin, 1000 * volts));
                }
            }
        }
    }
    out
}

/// The tables of the check: the timers' scenes, the ports' and the converters', each in runs of their own. `room` is how
/// many bytes a table may have, and how many words its log.
pub fn scripts(s: &Station, facts: &Facts, room: (u32, u32)) -> Vec<Script> {
    let mut random = Random::new(s.parts_seed);
    let mut out = Vec::new();
    for (count, which) in [(s.timer_scenes, 0), (s.port_scenes, 1), (s.converter_scenes, 2)] {
        let mut left = count;
        while left > 0 {
            let mut rows = Rows { table: Vec::new(), scenes: Vec::new(), clocks: 0 };
            open_gates(&mut rows, facts);
            if which == 2 {
                switch_on(&mut rows, facts);
            }
            while left > 0 && rows.fits(room) {
                match which {
                    0 => timer(&mut rows, &mut random, facts),
                    1 => {
                        let ports = ports(facts);
                        if !ports.is_empty() {
                            let which = one(&mut random, &ports);
                            port(&mut rows, &mut random, &facts.parts[which], false);
                        }
                    }
                    _ => converter(&mut rows, &mut random, facts),
                }
                left -= 1;
            }
            if which == 1 {
                // A key holds until the next reset, so these come last, one for each port.
                for k in ports(facts) {
                    port(&mut rows, &mut random, &facts.parts[k], true);
                }
            }
            rows.row(0, 0, 0, 0);
            out.push(Script { table: rows.table, scenes: rows.scenes, clocks: rows.clocks, fed: which == 2 });
        }
    }
    out
}

/// Gives the parts their clocks. The bits come from the chip's file. A part whose bit isn't set stays without.
fn open_gates(rows: &mut Rows, facts: &Facts) {
    let Some(clocks) = facts.parts.iter().find(|part| matches!(part.kind, PartKind::Clocks(_))) else { return };
    let mut gates: Vec<(u32, u32)> = Vec::new();
    for part in facts.parts.iter() {
        let used = matches!(part.kind, PartKind::Port(_) | PartKind::Timer(_) | PartKind::Converters(_));
        let Some((offset, bit)) = part.gate else { continue };
        if used {
            match gates.iter_mut().find(|gate| gate.0 == offset) {
                Some(gate) => gate.1 |= 1 << bit,
                None => gates.push((offset, 1 << bit)),
            }
        }
    }
    for (offset, bits) in gates {
        rows.store(clocks.base + offset, bits);
    }
    // Renode's fields of a port start at 0 whatever the platform's file says, and it only acts when a field changes.
    // So the first 0 for a field that isn't 0 after a reset would do nothing. One other value first mends that.
    for k in ports(facts) {
        for (offset, value) in [(0, u32::MAX), (0x08, u32::MAX), (0x0C, 0x5555_5555)] {
            rows.store(facts.parts[k].base + offset, value);
        }
    }
}

/// One of these, by lot.
fn one<T: Copy>(random: &mut Random, from: &[T]) -> T {
    from[random.under(from.len() as u32) as usize]
}

const CONTROL: u32 = 0x00;
const INTERRUPTS: u32 = 0x0C;
const STATUS: u32 = 0x10;
const EVENTS: u32 = 0x14;
const MODES: u32 = 0x18;
const OUTPUTS: u32 = 0x20;
const COUNT: u32 = 0x24;
const DIVIDER: u32 = 0x28;
const END: u32 = 0x2C;
const COMPARE: u32 = 0x34;
const MAIN: u32 = 0x44;

fn timer(rows: &mut Rows, random: &mut Random, facts: &Facts) {
    let timers: Vec<usize> =
        (0..facts.parts.len()).filter(|&k| matches!(facts.parts[k].kind, PartKind::Timer(_))).collect();
    if timers.is_empty() {
        return;
    }
    let which = one(random, &timers);
    let part = &facts.parts[which];
    let PartKind::Timer(timer) = &part.kind else { return };
    let base = part.base;
    let compares = part.interrupt.map(|own| timer.compare_interrupt.unwrap_or(own));
    // Mostly long periods of short counts. Now and then short periods of long counts, where one count shows.
    let (divide, end) = if random.often(70) {
        (random.under(8), 500 + random.under(19_500))
    } else {
        (100 + random.under(300), 20 + random.under(180))
    };
    let count = divide + 1;
    let period = (end as u64 + 1) * count as u64;

    // Back to how a reset leaves it, as far as this check uses it.
    rows.store(base + CONTROL, 0);
    rows.store(base + INTERRUPTS, 0);
    if timer.channels > 0 {
        rows.store(base + OUTPUTS, 0);
        rows.store(base + MODES, 0);
        rows.store(base + MODES + 4, 0);
    }
    rows.store(base + DIVIDER, divide);
    rows.store(base + END, end);
    rows.store(base + EVENTS, 1);
    rows.store(base + STATUS, 0);
    rows.take_back(part.interrupt);
    rows.take_back(compares);

    let ways = if timer.channels > 0 { 8 } else { 6 };
    let way = random.under(ways);
    let what = format!("{}, divider {}, end {}", part.id, divide, end);
    let (updated, go) = (base + STATUS, base + CONTROL);
    match way {
        0 | 1 => {
            // It goes round a few times, and its interrupt waits from the first time on.
            rows.scene("timer goes round", what);
            rows.store(base + INTERRUPTS, 1);
            rows.waits("interrupt before", part.interrupt);
            rows.mark();
            rows.store(go, 1);
            for name in ["first update", "second update", "third update"] {
                rows.time(name, updated, 1, 1);
                rows.store(updated, !1);
            }
            rows.load("flag after it was cleared", Kind::Bits, updated, 1);
            rows.load("count after an update", Kind::Count(count), base + COUNT, u32::MAX);
            rows.waits("interrupt after", part.interrupt);
            rows.clocks += 3 * period;
        }
        2 => {
            rows.scene("timer stops by itself", what);
            rows.mark();
            rows.store(go, 1 | 1 << 3);
            rows.time("update", updated, 1, 1);
            rows.load("control", Kind::Bits, go, 0x8F);
            rows.load("count", Kind::Bits, base + COUNT, u32::MAX);
            rows.waits("interrupt that was not asked for", part.interrupt);
            rows.clocks += period;
        }
        3 => {
            // Updates are switched off. Half a period from an update, so that a count more or less doesn't matter.
            rows.scene("timer without updates", what);
            rows.mark();
            rows.store(go, 1 | 1 << 1);
            rows.delay((period * 5 / 2) as u32);
            rows.load("count", Kind::Count(count), base + COUNT, u32::MAX);
            rows.load("flag", Kind::Bits, updated, 1);
            rows.clocks += period * 5 / 2;
        }
        4 => {
            // A new end. With the preload bit it holds from the next period on, without it at once.
            let new = if divide < 100 { 500 + random.under(19_500) } else { 20 + random.under(180) };
            let waits = random.often(60);
            rows.scene("timer with a new end", format!("{}, then {}{}", what, new, if waits { ", which waits" } else { "" }));
            rows.mark();
            rows.store(go, 1 | (waits as u32) << 7);
            if waits {
                rows.store(base + END, new);
            }
            rows.time("first update", updated, 1, 1);
            rows.store(updated, !1);
            if !waits {
                rows.store(base + END, new);
            }
            rows.time("second update", updated, 1, 1);
            rows.load("end", Kind::Bits, base + END, u32::MAX);
            rows.clocks += period + (new as u64 + 1) * count as u64;
        }
        5 => {
            // From a count that the program sets. A wide timer from near its top, without an end.
            let from = if timer.wide { u32::MAX - end } else { random.under(end) };
            rows.scene("timer from a count", format!("{}, from {}", what, from));
            if timer.wide {
                rows.store(base + END, u32::MAX);
            }
            rows.store(base + COUNT, from);
            rows.load("count before", Kind::Bits, base + COUNT, u32::MAX);
            rows.mark();
            rows.store(go, 1);
            rows.time("update", updated, 1, 1);
            rows.load("count after", Kind::Count(count), base + COUNT, u32::MAX);
            rows.clocks += period;
        }
        6 => {
            // A compare without a pin. Its interrupt is on, because Renode only shows the flag then.
            let channel = random.under(timer.channels);
            let value = 1 + random.under(end - 1);
            rows.scene("timer compares", format!("{}, channel {} at {}", what, channel + 1, value));
            rows.store(base + COMPARE + 4 * channel, value);
            // It is 0 already. But a channel in Renode has a count of its own, which may be left from an earlier scene.
            rows.store(base + COUNT, 0);
            rows.store(base + INTERRUPTS, 2 << channel);
            rows.waits("interrupt before", compares);
            rows.mark();
            rows.store(go, 1);
            rows.time("first match", updated, 2 << channel, 2 << channel);
            rows.waits("interrupt after", compares);
            rows.store(updated, !(2 << channel));
            rows.load("flag after it was cleared", Kind::Bits, updated, 2 << channel);
            rows.time_from("second match", updated, 2 << channel, 2 << channel, (end + value) * count);
            rows.load("compare value", Kind::Bits, base + COMPARE + 4 * channel, u32::MAX);
            rows.clocks += 2 * period;
        }
        _ => drive(rows, random, facts, which, what, end, period),
    }
    rows.store(base + INTERRUPTS, 0);
    rows.load("divider", Kind::Bits, base + DIVIDER, u32::MAX);
    rows.store(go, 0);
}

/// A timer drives a pin, and the program looks at the pin.
fn drive(rows: &mut Rows, random: &mut Random, facts: &Facts, which: usize, what: String, end: u32, period: u64) {
    let wires: Vec<usize> = (0..facts.wires.len()).filter(|&k| facts.wires[k].2 == which).collect();
    if wires.is_empty() {
        return;
    }
    let (pin, role, _, channel) = facts.wires[one(random, &wires)];
    let ports = facts.parts.iter().find(|part| matches!(&part.kind, PartKind::Port(port) if port.letter == pin.letter));
    let (Some(port), base) = (ports.map(|port| port.base), facts.parts[which].base) else { return };
    let advanced = matches!(&facts.parts[which].kind, PartKind::Timer(timer) if timer.advanced);
    let (channel, number) = (channel as u32, pin.number as u32);
    // Not so near the ends that the program couldn't see both levels.
    let value = end / 4 + random.under(end / 2);
    let falls = random.often(60);
    rows.scene(
        "timer drives a pin",
        format!("{}, channel {} at {} on {}{}", what, channel + 1, value, (b'A' + pin.letter) as char, number),
    );
    // Every other pin is analog, and reads as low.
    rows.store(port + 0x20 + 4 * (number / 8), role << (4 * (number % 8)));
    rows.store(port, !(1 << (2 * number)));
    rows.store(base + MODES + 4 * (channel / 2), (if falls { 6 } else { 7 } << 4 | 1 << 3) << (8 * (channel % 2)));
    rows.store(base + COMPARE + 4 * channel, value);
    rows.store(base + COUNT, 0);
    rows.store(base + EVENTS, 1);
    rows.store(base + OUTPUTS, 1 << (4 * channel));
    if advanced {
        rows.store(base + MAIN, 1 << 15);
    }
    rows.store(base + STATUS, 0);
    rows.mark();
    rows.store(base + CONTROL, 1);
    rows.time("update", base + STATUS, 1, 1);
    let bit = 1 << number;
    let (before, after) = if falls { (bit, 0) } else { (0, bit) };
    rows.load("pin at the start of a period", Kind::Bits, port + 0x10, 0xFFFF);
    rows.time("pin at the match", port + 0x10, bit, after);
    rows.time("pin at the next period", port + 0x10, bit, before);
    rows.store(base + OUTPUTS, 0);
    rows.store(port, u32::MAX);
    rows.clocks += 2 * period;
}

/// The places of the ports among the chip's parts.
fn ports(facts: &Facts) -> Vec<usize> {
    (0..facts.parts.len()).filter(|&k| matches!(facts.parts[k].kind, PartKind::Port(_))).collect()
}

/// The program sets a port's registers, and reads what the pins do. With a key, it fixes some of them first.
fn port(rows: &mut Rows, random: &mut Random, part: &PartFacts, key: bool) {
    let base = part.base;
    // Inputs, outputs and analog pins. A pin lent to a part that gives it nothing keeps its old level in Renode.
    let modes = |random: &mut Random| {
        let drawn = random.next();
        (0..16).map(|k| [0, 1, 1, 3][(drawn >> (2 * k) & 3) as usize] << (2 * k)).sum::<u32>()
    };
    // No resistor, one up or one down. The fourth setting means nothing.
    let pulls = |random: &mut Random| {
        let drawn = random.next();
        (0..16).map(|k| [0, 0, 1, 2][(drawn >> (2 * k) & 3) as usize] << (2 * k)).sum::<u32>()
    };
    let mut what = part.id.clone();
    let (mode, pull) = (modes(random), pulls(random));
    rows.scene(if key { "port with a key" } else { "port" }, String::new());
    rows.store(base, mode);
    rows.store(base + 0x0C, pull);
    if key {
        let pins = random.next() & 0xFFFF;
        let other = pins ^ 1 << random.under(16);
        // The right way: the same pins three times, with bit 16 set, clear and set, and a read. Or a slip in the
        // second. That ends with bit 16 clear, because Renode shows the last one that was written.
        let steps = if random.often(70) { [1 << 16 | pins, pins, 1 << 16 | pins] } else { [1 << 16 | pins, other, pins] };
        what.push_str(&format!(", key {:x?}", steps));
        for step in steps {
            rows.store(base + 0x1C, step);
        }
        rows.load("key", Kind::Bits, base + 0x1C, 0x1_FFFF);
        rows.load("key again", Kind::Bits, base + 0x1C, 0x1_FFFF);
    }
    for _ in 0..4 + random.under(8) {
        let value = random.next();
        match random.under(9) {
            0 => rows.store(base, modes(random)),
            1 => rows.store(base + 0x08, value),
            2 => rows.store(base + 0x0C, pulls(random)),
            3 => rows.store(base + 0x14, value & 0xFFFF),
            4 | 5 => rows.store(base + 0x18, value),
            6 => rows.store(base + 0x28, value & 0xFFFF),
            7 => rows.store(base + 0x20 + 4 * (value & 1), random.next()),
            // The half that sets, alone.
            _ => rows.row(STORE_HALF, base + 0x18, value & 0xFFFF, 0),
        }
        rows.load("pins", Kind::Bits, base + 0x10, 0xFFFF);
        rows.load("output register", Kind::Bits, base + 0x14, 0xFFFF);
    }
    for (name, offset) in [("modes", 0), ("speeds", 0x08), ("resistors", 0x0C), ("roles, low", 0x20), ("roles, high", 0x24)] {
        rows.load(name, Kind::Bits, base + offset, u32::MAX);
    }
    if let Some(scene) = rows.scenes.last_mut() {
        scene.what = what;
    }
}

const FLAGS: u32 = 0x00;
const ASKS: u32 = 0x04;
const SWITCH: u32 = 0x08;
const SETTINGS: u32 = 0x0C;
const SAMPLING: u32 = 0x14;
const ORDER: u32 = 0x30;
const DATA: u32 = 0x40;
const INJECTED: u32 = 0x4C;
const RESULTS: u32 = 0x80;
const COMMON: u32 = 0x308;
/// The supply of a converter is on, and so is the converter.
const RUNS: u32 = 1 << 28 | 1;

/// Switches every converter on, as ST's manual says, section 21.4.6 to 21.4.9.
fn switch_on(rows: &mut Rows, facts: &Facts) {
    for part in facts.parts.iter() {
        let PartKind::Converters(converters) = &part.kind else { continue };
        // The processor's clock, whole.
        rows.store(part.base + COMMON, 1 << 16);
        for unit in 0..converters.inputs.len() as u32 {
            let base = part.base + 0x100 * unit;
            rows.scene("converter is switched on", format!("{} {}", part.id, unit + 1));
            rows.store(base + SWITCH, 0);
            rows.store(base + SWITCH, 1 << 28);
            rows.mark();
            rows.delay((converters.supply * facts.hertz as f64) as u32 + 50);
            rows.store(base + SWITCH, 1 << 28 | 1 << 31);
            rows.meet(base + SWITCH, 1 << 31, 0);
            rows.mark();
            rows.delay(50);
            rows.store(base + SWITCH, RUNS);
            rows.meet(base + FLAGS, 1, 1);
            rows.load("ready", Kind::Bits, base + FLAGS, 0x7F);
            rows.load("control", Kind::Bits, base + SWITCH, u32::MAX);
            rows.clocks += 2_000;
        }
    }
}

/// A sequence of one converter, regular or injected, started by the program. The sampling times are long, so that the
/// program is back in time for each result. Renode takes no time for one, so no time is compared.
fn converter(rows: &mut Rows, random: &mut Random, facts: &Facts) {
    let all: Vec<usize> =
        (0..facts.parts.len()).filter(|&k| matches!(facts.parts[k].kind, PartKind::Converters(_))).collect();
    if all.is_empty() {
        return;
    }
    let part = &facts.parts[one(random, &all)];
    let PartKind::Converters(converters) = &part.kind else { return };
    let unit = random.under(converters.inputs.len() as u32);
    let base = part.base + 0x100 * unit;
    let injected = random.often(40);
    let channels: Vec<u32> = converters.inputs[unit as usize]
        .iter()
        // An amplifier's channel has no voltage in Renode, and its injected sequence only has four bits for a channel.
        .filter(|input| matches!(input.1, Input::Pin(_)) && (!injected || input.0 < 16))
        .map(|input| input.0)
        .collect();
    if channels.is_empty() {
        return;
    }
    let most = if injected {
        4
    } else if random.often(30) {
        16
    } else {
        6
    };
    let length = 1 + random.under(most);
    let order: Vec<u32> = (0..length).map(|_| one(random, &channels)).collect();
    let what = format!("{} {}, channels {:?}", part.id, unit + 1, order);
    rows.scene(if injected { "injected sequence" } else { "regular sequence" }, what);
    // 247.5 or 640.5 clocks for each channel.
    let mut times = [0u32; 2];
    for channel in 0..20 {
        times[channel / 10] |= (6 + random.under(2)) << (3 * (channel % 10));
    }
    rows.store(base + SAMPLING, times[0]);
    rows.store(base + SAMPLING + 4, times[1]);
    // No queue for the injected sequence.
    rows.store(base + SETTINGS, 1 << 31);
    rows.take_back(part.interrupt);
    // In Renode the next conversion waits for the end of a time slice.
    rows.clocks += 2_000 * length as u64;
    if injected {
        rows.store(base + ASKS, 1 << 6);
        let places: u32 = order.iter().enumerate().map(|(k, &channel)| channel << (9 + 6 * k)).sum();
        rows.store(base + INJECTED, length - 1 | places);
        rows.store(base + SWITCH, RUNS | 1 << 3);
        for k in 0..length {
            rows.meet(base + FLAGS, 1 << 5, 1 << 5);
            if k + 1 < length {
                rows.load("not over yet", Kind::Bits, base + FLAGS, 1 << 6);
            }
            rows.store(base + FLAGS, 1 << 5);
        }
        rows.waits("interrupt", part.interrupt);
        rows.load("flags at the end", Kind::Bits, base + FLAGS, 0x7C);
        rows.load("control at the end", Kind::Bits, base + SWITCH, u32::MAX);
        for k in 0..length {
            rows.load(["first", "second", "third", "fourth"][k as usize], Kind::Code, base + RESULTS + 4 * k, u32::MAX);
        }
        rows.store(base + FLAGS, 1 << 6);
    } else {
        rows.store(base + ASKS, 1 << 3);
        let mut orders = [length - 1, 0, 0, 0];
        for (k, &channel) in order.iter().enumerate() {
            let slot = k + 1;
            orders[slot / 5] |= channel << (6 * (slot % 5));
        }
        for (k, &value) in orders.iter().enumerate() {
            rows.store(base + ORDER + 4 * k as u32, value);
        }
        rows.store(base + SWITCH, RUNS | 1 << 2);
        for k in 0..length {
            rows.meet(base + FLAGS, 1 << 2, 1 << 2);
            if k + 1 < length {
                rows.load("not over yet", Kind::Bits, base + FLAGS, 1 << 3);
            }
            rows.load("data", Kind::Code, base + DATA, u32::MAX);
        }
        rows.waits("interrupt", part.interrupt);
        rows.load("flags at the end", Kind::Bits, base + FLAGS, 0x7C);
        rows.load("control at the end", Kind::Bits, base + SWITCH, u32::MAX);
        rows.store(base + FLAGS, 1 << 3);
    }
    rows.store(base + ASKS, 0);
    rows.load("flags after they were cleared", Kind::Bits, base + FLAGS, 0x7C);
}

/// Whether two words of a log say the same, within the station's limits.
fn agree(kind: Kind, one: u32, two: u32, clocks: u32, codes: u32) -> bool {
    match kind {
        Kind::Bits => one == two,
        Kind::Clocks(_) => one.abs_diff(two) <= clocks,
        Kind::Count(clocks_each) => one.abs_diff(two) <= clocks / clocks_each + 1,
        Kind::Code => one.abs_diff(two) <= codes,
    }
}

/// The words of a scene that say something else: which, ours, the referee's. If `possible`, a time of the referee's
/// that its own timer couldn't have reached is left out.
pub fn apart(s: &Station, scene: &Scene, one: &[u32], two: &[u32], possible: bool) -> Vec<(&'static str, u32, u32)> {
    let mut out = Vec::new();
    for (k, &(name, kind)) in scene.logs.iter().enumerate() {
        let (a, b) = (one.get(k).copied().unwrap_or(0), two.get(k).copied().unwrap_or(1));
        if possible && matches!(kind, Kind::Clocks(floor) if b < floor) {
            continue;
        }
        if !agree(kind, a, b, s.part_clocks_apart, s.codes_apart) {
            out.push((name, a, b));
        }
    }
    out
}
