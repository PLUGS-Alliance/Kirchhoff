//! Runs the crate `cortex` beside Renode on the same programs, and judges how far apart the two are.
//!
//! `cortexcheck run STATION CHECK CHIP OUT RENODE` makes the programs of a check (`instructions`, `exceptions`,
//! `protection`, `watchdog` or `parts`), runs them in Renode and in our model, and judges. It keeps the programs and Renode's answers in `OUT`.
//! `cortexcheck judge STATION CHECK CHIP OUT` judges again with the answers in `OUT`, and starts no referee.
//! `cortexcheck planted STATION CHECK CHIP OUT` plants the station's faults in our model, one at a time, against the
//! same answers, and passes only if the judge refuses every one.
//! `cortexcheck firmware STATION FOLDER [DEVICE]` runs a device's own program in our model, with no referee: see `trial`.
//! DEVICE stands in for the device file that the station names.
//!
//! It is started from the repository's root. The exit code is 0 for a pass, 1 for a fail, 2 if it couldn't judge.
//! The station's file holds the chips, the cases, the seeds, the limits and the planted faults. This program holds none.

use cortex::decode::{Kind, KINDS};
use cortex::board::{Board, Pin, Source};
use cortex::facts::{self, Facts, PartFacts, PartKind};
use cortex::flaws::{PartFlaw, PART_FLAWS};
use cortex::mpu::{Flaw, FLAWS};
use cortex::watchdog::Slow;
use cortex::Chip;
use cortexcheck_core::judge::{self, Apart, Follower};
use cortexcheck_core::one::{self, Tally, Test};
use cortexcheck_core::parts::{self, Scene};
use cortexcheck_core::places::{places, Places};
use cortexcheck_core::random::Random;
use cortexcheck_core::renode::{self, Job};
use cortexcheck_core::station::{self, Station, Watch};
use cortexcheck_core::{elf, guards, pairs, scenes};

mod trial;

/// How many of the tests that differ are shown for each kind.
const SHOWN: usize = 2;

struct Program {
    id: String,
    image: Vec<u8>,
    /// What each part of it tests, for the instructions.
    tests: Vec<Test>,
    /// What each word of its log is, for the parts.
    scenes: Vec<Scene>,
    /// Whether voltages stand at the converters' pins.
    fed: bool,
    /// How long it may run, in thousandths of a second of the chip's time.
    millis: u32,
}

impl Program {
    fn new(id: String, image: Vec<u8>, millis: u32) -> Program {
        Program { id, image, tests: Vec::new(), scenes: Vec::new(), fed: false, millis }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let count = args.len();
    let code = if count == 7 && args[1] == "run" {
        check(&args, Some(&args[6]))
    } else if count == 6 && args[1] == "judge" {
        check(&args, None)
    } else if count == 6 && args[1] == "planted" {
        planted(&args)
    } else if (count == 4 || count == 5) && args[1] == "firmware" {
        trial::run(&args[2], &args[3], args.get(4).map(|device| device.as_str()))
    } else {
        Err(String::from("usage: cortexcheck run STATION CHECK CHIP OUT RENODE | judge|planted STATION CHECK CHIP OUT | \
             firmware STATION FOLDER [DEVICE]"))
    };
    std::process::exit(match code {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(why) => {
            println!("cortexcheck: {}", why);
            2
        }
    });
}

fn text(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|_| format!("can't read {}", path))
}

struct Setting {
    station: Station,
    facts: Facts,
    places: Places,
    check: String,
    out: String,
}

fn setting(args: &[String]) -> Result<Setting, String> {
    let station = station::read(&text(&args[2])?).map_err(|why| format!("{}: {}", args[2], why))?;
    let path = format!("chips/{}.json", args[4]);
    let facts = facts::read(&text(&path)?).map_err(|why| format!("{}: {}", path, why))?;
    if !station.chips.contains(&args[4]) {
        return Err(format!("the station has no chip {}", args[4]));
    }
    let places = places(&facts)?;
    Ok(Setting { station, facts, places, check: args[3].clone(), out: format!("{}/{}-{}", args[5], args[3], args[4]) })
}

/// Assembles a program with Rust's own assembler.
fn assemble(s: &Setting, program: &str, names: &[(&str, u32)]) -> Result<Vec<u8>, String> {
    let mut source = String::from(
        "#![feature(no_core, rustc_attrs)]\n#![allow(internal_features)]\n#![no_core]\n#![crate_type = \"rlib\"]\n\
         #[rustc_builtin_macro]\nmacro_rules! global_asm { () => {}; }\n\
         global_asm!(r#\".section .image,\"ax\"\n",
    );
    for (name, value) in names {
        source.push_str(&format!(".equ {}, {:#x}\n", name, value));
    }
    source.push_str(&text(&format!("cortexcheck/programs/{}.s", program))?);
    source.push_str("\n\"#, options(raw));\n");
    let (from, to) = (format!("{}/{}.rs", s.out, program), format!("{}/{}.o", s.out, program));
    std::fs::write(from.as_str(), source.as_bytes()).map_err(|_| format!("can't write {}", from))?;
    let toolchain = format!("+{}", s.station.toolchain);
    let done = run::run(
        "rustc",
        &[&toolchain, "--target", "thumbv7em-none-eabi", "--emit", "obj", "-o", &to, &from],
        None,
        None,
    )?;
    if !done.succeeded() {
        return Err(format!("{}: {}", from, String::from_utf8_lossy(&done.stderr)));
    }
    let object = std::fs::read(to.as_str()).map_err(|_| format!("can't read {}", to))?;
    elf::section(&object, ".image")
}

/// The programs of the check. The same station and chip always give the same bytes.
fn programs(s: &Setting) -> Result<Vec<Program>, String> {
    match s.check.as_str() {
        "instructions" => instructions(s),
        "exceptions" => exceptions(s),
        "protection" => protection(s),
        "watchdog" => watchdogs(s),
        "parts" => part_scenes(s),
        other => Err(format!("no check '{}'", other)),
    }
}

fn instructions(s: &Setting) -> Result<Vec<Program>, String> {
    let p = &s.places;
    let with = |table: u32, count: u32| {
        let mut names = p.names();
        names.push(("TABLE", table));
        names.push(("COUNT", count));
        assemble(s, "one", &names)
    };
    // The program's length doesn't depend on the values, so a first try gives it.
    let length = with(p.code, 1)?.len() as u32;
    let count = one::fits(p, length).min(s.station.tests);
    let mut random = Random::new(s.station.seed);
    let mut tally = Tally::new(s.station.least);
    let mut made = Vec::new();
    for k in 0..s.station.tests.div_ceil(count) {
        let batch = one::batch(&mut random, p, &s.station.departures, length, count, &mut tally);
        let monitor = with(batch.table, count)?;
        if monitor.len() as u32 != length {
            return Err(String::from("the program's length changed with its numbers"));
        }
        let image = one::image(p, &monitor, &batch);
        // A test and its record take some 900 clocks, at 16 million a second.
        let mut program = Program::new(format!("{}", k), image, 10 + count / 10);
        program.tests = batch.tests;
        made.push(program);
    }
    Ok(made)
}

fn exceptions(s: &Setting) -> Result<Vec<Program>, String> {
    let p = &s.places;
    let end = (p.ram + p.ram_size - scenes::LONGEST).max(p.records + 4);
    let with = |table: u32, count: u32| {
        let mut names = p.names();
        names.push(("TABLE", table));
        names.push(("COUNT", count));
        names.push(("LOG_END", end));
        assemble(s, "exceptions", &names)
    };
    let length = with(p.code, 1)?.len() as u32;
    let start = length + 63 & !63;
    // Each program stops when its log is full, so it gets a few more than usually fit.
    let count = ((end - p.records) / 1200 + 1).min(s.station.scenarios);
    let mut random = Random::new(s.station.scenario_seed);
    let mut made = Vec::new();
    for k in 0..s.station.scenarios.div_ceil(count) {
        let mut image = with(p.code + start, count)?;
        image.resize(start as usize, 0);
        image.extend_from_slice(&scenes::table(&mut random, p, count));
        made.push(Program::new(format!("{}", k), image, 60));
    }
    Ok(made)
}

fn protection(s: &Setting) -> Result<Vec<Program>, String> {
    let p = &s.places;
    if s.facts.processor.mpu_regions < 8 {
        return Err(format!("{} has fewer than the eight regions that the program sets", s.facts.id));
    }
    let end = p.ram + p.ram_size.min(guards::LOG_TOP) - guards::LONGEST;
    let with = |table: u32, count: u32| {
        let mut names = p.names();
        names.push(("RAM", p.ram));
        names.push(("ARENA", p.ram + guards::ARENA));
        // 32 KB that everyone may read and run.
        names.push(("CODE_SHAPE", 0x060B_001D));
        names.push(("TABLE", table));
        names.push(("COUNT", count));
        names.push(("LOG_END", end));
        assemble(s, "protection", &names)
    };
    let length = with(p.code, 1)?.len() as u32;
    let start = length + 63 & !63;
    // Each program stops when its log is full, so it gets a few more than usually fit.
    let count = ((end - p.records) / 48 + 1).min(s.station.guards);
    let mut random = Random::new(s.station.guards_seed);
    let mut made = Vec::new();
    for k in 0..s.station.guards.div_ceil(count) {
        let mut image = with(p.code + start, count)?;
        image.resize(start as usize, 0);
        image.extend_from_slice(&guards::table(&mut random, p.ram, count));
        made.push(Program::new(format!("{}", k), image, 60));
    }
    Ok(made)
}

/// The scenes for ports, timers and converters. The program is the same each time, and its table comes after it.
fn part_scenes(s: &Setting) -> Result<Vec<Program>, String> {
    let p = &s.places;
    let with = |table: u32| {
        let mut names = p.names();
        names.push(("TABLE", table));
        assemble(s, "parts", &names)
    };
    let length = with(p.code)?.len() as u32;
    let start = length + 63 & !63;
    let monitor = with(p.code + start)?;
    let mut made = Vec::new();
    for (k, script) in parts::scripts(&s.station, &s.facts, (p.code_size - start, p.room() / 4)).into_iter().enumerate() {
        if script.scenes.is_empty() {
            return Err(format!("{} has no part of a kind that the check draws scenes for", s.facts.id));
        }
        let mut image = monitor.clone();
        image.resize(start as usize, 0);
        image.extend_from_slice(&script.table);
        // The clocks are only about right, so half as many again, and some.
        let millis = 20 + (script.clocks * 1500 / s.facts.hertz) as u32;
        let mut program = Program::new(format!("{}", k), image, millis);
        program.scenes = script.scenes;
        program.fed = script.fed;
        made.push(program);
    }
    Ok(made)
}

/// The chip's watchdog, its clock, and whether it is ST's kind.
fn watchdog(facts: &Facts) -> Result<(&PartFacts, Slow, bool), String> {
    for part in facts.parts.iter() {
        match part.kind {
            PartKind::Independent(slow) => return Ok((part, slow, true)),
            PartKind::Requests(slow) => return Ok((part, slow, false)),
            _ => {}
        }
    }
    Err(String::from("the chip has no watchdog"))
}

fn watchdogs(s: &Setting) -> Result<Vec<Program>, String> {
    let mut made = Vec::new();
    for watch in s.station.watches.iter().filter(|watch| watch.chip == s.facts.id) {
        let (part, _, st) = watchdog(&s.facts)?;
        let kind = if st { 1 } else { 2 };
        let mut names = s.places.names();
        names.push(("HERTZ", s.facts.hertz as u32));
        names.push(("WATCHDOG", part.base));
        names.push(("KIND", kind));
        names.push(("PRESCALER", watch.prescaler));
        names.push(("RELOAD", watch.reload));
        names.push(("WINDOW", watch.window));
        names.push(("FIRST_FEED", watch.first_feed as u32));
        names.push(("FEEDS", watch.feeds));
        names.push(("APART", watch.apart));
        let image = assemble(s, "watchdog", &names)?;
        made.push(Program::new(watch.id.clone(), image, watch.runs));
    }
    Ok(made)
}

/// What is wrong with our model on purpose.
#[derive(Clone, Copy)]
enum Plant {
    None,
    Kind(Kind, Kind),
    Flaw(Flaw),
    Part(PartFlaw),
}

/// The flaw of a part that has this name.
fn part_flaw(name: &str) -> Result<PartFlaw, String> {
    match PART_FLAWS.iter().find(|flaw| format!("{:?}", flaw) == name) {
        Some(flaw) => Ok(*flaw),
        None => Err(format!("no flaw '{}' of a part", name)),
    }
}

/// The departure that no bent model shows: a time that the referee's own timer couldn't have reached.
const TOO_EARLY: &str = "none";

/// How our model is bent to do as the referee does.
#[derive(Clone, Default)]
struct Bent {
    unit: Vec<Flaw>,
    parts: Vec<PartFlaw>,
}

/// The flaw of the protection unit that has this name.
fn flaw(name: &str) -> Result<Flaw, String> {
    match FLAWS.iter().find(|flaw| format!("{:?}", flaw) == name) {
        Some(flaw) => Ok(*flaw),
        None => Err(format!("no flaw '{}' of the protection unit", name)),
    }
}

/// Our model again, as it would be if it left the manual where Renode does: by each departure alone, and by all.
fn followers(s: &Setting, facts: &Facts, program: &Program, plant: Plant) -> Result<Vec<Follower>, String> {
    let mut made = Vec::new();
    let mut all = Bent::default();
    let from = match s.check.as_str() {
        "protection" => &s.station.followed,
        "parts" => &s.station.bent,
        _ => return Ok(made),
    };
    for departure in from.iter() {
        let mut one = Bent::default();
        if s.check == "protection" {
            one.unit.push(flaw(&departure.flaw)?);
        } else if departure.flaw == TOO_EARLY {
            continue;
        } else {
            one.parts.push(part_flaw(&departure.flaw)?);
        }
        all.unit.extend_from_slice(&one.unit);
        all.parts.extend_from_slice(&one.parts);
        made.push((departure.id.clone(), run_ours(s, facts, program, plant, &one)?));
    }
    if from.len() > 1 {
        made.push((String::from("several departures at once"), run_ours(s, facts, program, plant, &all)?));
    }
    Ok(made)
}

/// Runs a program in our model, and gives what it leaves in RAM.
fn ours(s: &Setting, facts: &Facts, program: &Program, plant: Plant) -> Result<Vec<u8>, String> {
    run_ours(s, facts, program, plant, &Bent::default())
}

fn run_ours(s: &Setting, facts: &Facts, program: &Program, plant: Plant, also: &Bent) -> Result<Vec<u8>, String> {
    let p = &s.places;
    let reference = if program.fed { s.station.reference } else { 0.0 };
    let mut chip = Chip::on(facts.clone(), Board { crystal: None, reference });
    match plant {
        Plant::None => {}
        Plant::Kind(from, to) => chip.planted = Some((from, to)),
        Plant::Flaw(flaw) => chip.spoil_protection(&[flaw]),
        Plant::Part(flaw) => chip.spoil_parts(&[flaw]),
    }
    chip.spoil_protection(&also.unit);
    chip.spoil_parts(&also.parts);
    if !chip.program(p.code, &program.image) {
        return Err(format!("program {} doesn't fit in the flash", program.id));
    }
    chip.power_up();
    if program.fed {
        for (pin, micro) in parts::volts(&s.station, &s.facts) {
            chip.drive(pin, Source { volts: micro as f64 / 1e6, ohms: 0.0, farads: 0.0 });
        }
    }
    let end = facts.hertz * program.millis as u64 / 1000;
    while chip.time < end && chip.halt.is_none() && chip.peek(p.variables + 12, 4) != Some(0x600D_F00D) {
        chip.run(10_000);
    }
    if let Some(why) = chip.halt.as_ref() {
        if let Plant::None = plant {
            return Err(format!("program {}: our model stopped: {}", program.id, why));
        }
    }
    chip.copy(p.ram, p.ram_size).ok_or(String::from("no RAM"))
}

fn referee(s: &Setting, programs: &[Program], path: &str) -> Result<(), String> {
    let write = |name: &str, bytes: &[u8]| {
        std::fs::write(name, bytes).map_err(|_| format!("can't write {}", name))
    };
    let platform = format!("{}/chip.repl", s.out);
    let mut described = renode::platform(&s.facts);
    if s.check == "parts" {
        described.push_str(&renode::parts(&s.facts, &parts::volts(&s.station, &s.facts), s.station.reference));
    }
    write(&platform, described.as_bytes())?;
    let mut jobs = Vec::new();
    for program in programs {
        let image = format!("{}/{}.bin", s.out, program.id);
        write(&image, &program.image)?;
        let seconds = format!("{}.{:03}", program.millis / 1000, program.millis % 1000);
        jobs.push(Job { image, out: format!("{}/{}.ram", s.out, program.id), seconds });
    }
    let p = &s.places;
    let script = renode::script(&s.facts, &platform, p.code, (p.ram, p.ram_size), s.station.mips, &jobs);
    let file = format!("{}/run.resc", s.out);
    write(&file, script.as_bytes())?;
    let include = format!("include @{}", file);
    let done = run::run(path, &["--console", "--plain", "--disable-gui", "-e", &include], None, None)?;
    write(&format!("{}/renode.log", s.out), &done.stdout)?;
    if !done.succeeded() {
        return Err(format!("Renode ended badly: see {}/renode.log", s.out));
    }
    Ok(())
}

fn theirs(s: &Setting, program: &Program) -> Result<Vec<u8>, String> {
    let path = format!("{}/{}.ram", s.out, program.id);
    let ram = std::fs::read(path.as_str()).map_err(|_| format!("no answer from Renode: {}", path))?;
    if ram.len() as u32 != s.places.ram_size {
        return Err(format!("{} has the wrong length", path));
    }
    Ok(ram)
}

/// What a comparison found.
struct Found {
    /// Tests, lines of a log, or watchdogs.
    compared: u32,
    apart: Vec<Apart>,
}

/// Compares the two answers to one program.
fn compare(
    s: &Setting,
    program: &Program,
    mine: &[u8],
    theirs: &[u8],
    followers: &[Follower],
    planted: bool,
) -> Result<Found, String> {
    let p = &s.places;
    let other = theirs;
    let (variables, records) = (p.variables - p.ram, p.records - p.ram);
    if !judge::finished(other, variables) {
        let next = judge::word(other, variables + 8).unwrap_or(0);
        let strayed = judge::word(other, variables + 12) == Some(0x0BAD_0BAD);
        let bits = match program.tests.get(next.wrapping_sub(1) as usize) {
            Some(test) => format!("{:?} {:04x?}", test.kind, test.halfwords),
            None => String::from("unknown"),
        };
        let how = if strayed { "started again" } else { "didn't finish" };
        return Err(format!("program {} {} in Renode at test {}: {}", program.id, how, next, bits));
    }
    let done = judge::finished(mine, variables);
    if !done && s.check != "watchdog" {
        println!("  program {}: ours didn't finish", program.id);
    }
    match s.check.as_str() {
        "instructions" => {
            // Two empty records would be equal, so both have to have written every one.
            let end = p.records + 4 * one::RECORD * (program.tests.len() as u32 + 1);
            for (who, ram) in [("Renode", other), ("ours", mine)] {
                let reached = judge::word(ram, variables).unwrap_or(0);
                if reached != end && (who == "Renode" || !planted) {
                    let next = judge::word(ram, variables + 8).unwrap_or(0);
                    return Err(format!("program {}: {} lost its records near test {}", program.id, who, next));
                }
            }
            let apart = judge::tests(&program.tests, mine, other, records, &s.station.departures);
            Ok(Found { compared: program.tests.len() as u32, apart })
        }
        "exceptions" => {
            let (main, names) = (&scenes::MAIN, &scenes::FIELDS);
            let (compared, apart) =
                judge::logs(&s.check, mine, other, variables, (records, p.ram), main, names, &s.station.departures);
            Ok(Found { compared, apart })
        }
        "protection" => {
            let (main, names) = (&guards::MAIN, &guards::FIELDS);
            let (compared, apart) =
                judge::by_scene(followers, mine, other, variables, (records, p.ram), main, names);
            Ok(Found { compared, apart })
        }
        "parts" => {
            let (one, other) = (&judge::words(mine, records), &judge::words(other, records));
            let follow: Vec<(&String, Vec<u32>)> =
                followers.iter().map(|(name, ram)| (name, judge::words(ram, records))).collect();
            let end = p.records + 4 * program.scenes.iter().map(|scene| scene.logs.len() as u32).sum::<u32>();
            for (who, ram) in [("Renode", theirs), ("ours", mine)] {
                if judge::word(ram, variables) != Some(end) && (who == "Renode" || !planted) {
                    return Err(format!("program {}: {}'s log has the wrong length", program.id, who));
                }
            }
            let mut apart = Vec::new();
            let mut at = 0;
            for (k, scene) in program.scenes.iter().enumerate() {
                let next = at + scene.logs.len();
                let words = parts::apart(&s.station, scene, &one[at..next], &other[at..next], false);
                if !words.is_empty() {
                    let same = |ram: &Vec<u32>, possible: bool| {
                        parts::apart(&s.station, scene, &ram[at..next], &other[at..next], possible).is_empty()
                    };
                    let mut known = follow.iter().find(|(_, ram)| same(ram, false)).map(|(name, _)| (*name).clone());
                    if known.is_none() && (same(one, true) || follow.iter().any(|(_, ram)| same(ram, true))) {
                        known = s.station.bent.iter().find(|one| one.flaw == TOO_EARLY).map(|one| one.id.clone());
                    }
                    apart.push(Apart { at: k as u32, kind: scene.kind.clone(), what: scene.what.clone(), words, known });
                }
                at = next;
            }
            Ok(Found { compared: program.scenes.len() as u32, apart })
        }
        _ => {
            let Some(watch) = s.station.watches.iter().find(|watch| watch.id == program.id) else {
                return Err(format!("no case {}", program.id));
            };
            let count = |ram: &[u8]| judge::word(ram, variables + 4).unwrap_or(0);
            let mut apart = Vec::new();
            let (one, two, formula, allowed) = times(s, watch, count(mine), count(other));
            println!(
                "  {}: ours {} ms, Renode {} ms, formula {} ms, allowed {} us apart{}",
                watch.id, one, two, formula, allowed, if done { "" } else { ", and ours didn't bite" }
            );
            let far = |a: u32, b: u32| a.abs_diff(b) as u64 * 1000 > allowed;
            if !done || far(one, two) || far(one, formula) {
                apart.push(Apart {
                    at: 0,
                    kind: String::from("watchdog"),
                    what: watch.id.clone(),
                    words: vec![("milliseconds", one, two)],
                    known: None,
                });
            }
            Ok(Found { compared: 1, apart })
        }
    }
}

/// Both counts, the formula's, and how far apart they may be in millionths of a second.
fn times(s: &Setting, watch: &Watch, mine: u32, other: u32) -> (u32, u32, u32, u64) {
    let (hertz, st) = watchdog(&s.facts).map_or((1, false), |(_, slow, st)| (slow.hertz, st));
    let divider = if st { 4u64 << watch.prescaler } else { 1 };
    let count = 1_000_000 * divider / hertz;
    let from = if st && !watch.first_feed && watch.feeds == 0 { 0xFFF } else { watch.reload as u64 };
    let whole = (from + 1) * divider * 1000 / hertz;
    // Fed while more than the window is left, ST's bites at once.
    let left = (watch.reload as u64).saturating_sub(watch.apart as u64 * hertz / 1000 / divider);
    let early = st && watch.feeds > 0 && left > watch.window as u64;
    let formula = if early { 0 } else { whole as u32 };
    (mine, other, formula, s.station.counts_apart as u64 * count + s.station.ticks_apart as u64 * 1000)
}

/// Asks LLVM and the decoder which bits are an instruction. The chip doesn't matter, only its processor.
fn encodings(s: &Setting, ask: bool) -> Result<bool, String> {
    let mut random = Random::new(s.station.longs_seed);
    let questions = pairs::questions(&mut random, s.station.longs);
    let (asked, answered) = (format!("{}/pairs", s.out), format!("{}/answers", s.out));
    if ask {
        std::fs::write(asked.as_str(), pairs::bytes(&questions)).map_err(|_| format!("can't write {}", asked))?;
        let toolchain = format!("+{}", s.station.toolchain);
        let found = run::run("rustc", &[&toolchain, "--print", "target-libdir"], None, None)?;
        let folder = String::from_utf8_lossy(&found.stdout).trim().to_string();
        let host = run::run("rustc", &[&toolchain, "--print", "sysroot"], None, None)?;
        let library = format!("{}/lib", String::from_utf8_lossy(&host.stdout).trim());
        if !found.succeeded() || !host.succeeded() || folder.is_empty() {
            return Err(format!("no toolchain {}", s.station.toolchain));
        }
        let mut name = String::new();
        for entry in std::fs::read_dir(library.as_str()).map_err(|_| format!("can't list {}", library))? {
            let Ok(entry) = entry else { continue };
            let file = entry.file_name().to_string_lossy().to_string();
            if file.starts_with("libLLVM.so") {
                name = file;
            }
        }
        let program = format!("{}/llvm", s.out);
        let link = format!("link-arg={}/{}", library, name);
        let path = format!("link-arg=-Wl,-rpath,{}", library);
        let made = run::run(
            "rustc",
            &[&toolchain, "--edition", "2021", "-O", "-C", &link, "-C", &path, "-o", &program,
              "cortexcheck/referees/llvm.rs"],
            None,
            None,
        )?;
        if !made.succeeded() {
            return Err(format!("llvm.rs: {}", String::from_utf8_lossy(&made.stderr)));
        }
        let done = run::run(&program, &[&asked, &answered], None, None)?;
        if !done.succeeded() {
            return Err(format!("LLVM's disassembler: {}", String::from_utf8_lossy(&done.stderr)));
        }
    }
    let theirs = std::fs::read(answered.as_str()).map_err(|_| format!("no answers from LLVM: {}", answered))?;
    if theirs.len() != questions.len() {
        return Err(format!("{} has the wrong length", answered));
    }
    let answers = pairs::judge(&questions, &theirs, &s.station.llvm);
    for &(h, l, ours, other) in answers.apart.iter().take(40) {
        println!("  {:04x} {:04x}: ours {} bytes, LLVM {}: {:?}", h, l, ours, other, cortex::decode::decode(h, l).kind);
    }
    let apart = answers.apart.len() as u32;
    let passed = apart <= s.station.encodings_apart && answers.compared > 0;
    println!(
        "{}: encodings: {} compared, {} equal, {} where LLVM leaves Arm's manual, {} apart; left out: {} of the \
         coprocessors, {} unpredictable",
        if passed { "PASS" } else { "FAIL" }, answers.compared, answers.compared - answers.known - apart, answers.known,
        apart, answers.coprocessor, answers.unpredictable
    );
    Ok(passed)
}

fn check(args: &[String], path: Option<&String>) -> Result<bool, String> {
    let s = setting(args)?;
    if s.check == "encodings" {
        return encodings(&s, path.is_some());
    }
    let programs = programs(&s)?;
    if let Some(path) = path {
        referee(&s, &programs, path)?;
    }
    let mut compared = 0;
    let mut apart: Vec<Apart> = Vec::new();
    let mut kinds: Vec<(String, u32)> = Vec::new();
    for program in programs.iter() {
        for test in program.tests.iter() {
            let name = format!("{:?}", test.kind);
            match kinds.iter_mut().find(|kind| kind.0 == name) {
                Some(kind) => kind.1 += 1,
                None => kinds.push((name, 1)),
            }
        }
        let mine = ours(&s, &s.facts, program, Plant::None)?;
        let kept = format!("{}/{}.ours", s.out, program.id);
        std::fs::write(kept.as_str(), &mine).map_err(|_| format!("can't write {}", kept))?;
        let followers = followers(&s, &s.facts, program, Plant::None)?;
        let found = compare(&s, program, &mine, &theirs(&s, program)?, &followers, false)?;
        compared += found.compared;
        for mut one in found.apart {
            one.what = format!("{} (program {})", one.what, program.id);
            apart.push(one);
        }
    }
    show(&apart);
    let thin: Vec<&(String, u32)> = kinds.iter().filter(|kind| kind.1 < s.station.least).collect();
    for kind in thin.iter() {
        println!("  only {} tests of {}, and the station asks for {}", kind.1, kind.0, s.station.least);
    }
    let unknown = apart.iter().filter(|one| one.known.is_none()).count() as u32;
    let passed = unknown <= s.station.words_apart && thin.is_empty() && compared > 0;
    println!(
        "{}: {} on {}: {} compared, {} equal, {} differ only where Renode leaves the maker's manual, {} apart{}",
        if passed { "PASS" } else { "FAIL" },
        s.check,
        s.facts.id,
        compared,
        compared - apart.len() as u32,
        apart.len() as u32 - unknown,
        unknown,
        if kinds.is_empty() { String::new() } else { format!(", {} kinds of instruction", kinds.len()) }
    );
    Ok(passed)
}

/// Shows the differences by kind: how many, and the first few in full. Then how often each departure was met.
fn show(apart: &[Apart]) {
    let mut seen: Vec<(String, usize)> = Vec::new();
    let mut count = |name: &String| match seen.iter_mut().find(|kind| kind.0 == *name) {
        Some(kind) => {
            kind.1 += 1;
            kind.1
        }
        None => {
            seen.push((name.clone(), 1));
            1
        }
    };
    for one in apart {
        if let Some(id) = &one.known {
            count(&format!("differs only by {}", id));
            continue;
        }
        if count(&format!("{} apart", one.kind)) <= SHOWN {
            println!("  {} {}, number {}:", one.kind, one.what, one.at);
            for (field, mine, other) in one.words.iter().take(8) {
                println!("      {}: ours {:#010x}, Renode {:#010x}", field, mine, other);
            }
        }
    }
    for (name, count) in seen.iter() {
        println!("  {}: {}", name, count);
    }
}

fn planted(args: &[String]) -> Result<bool, String> {
    let s = setting(args)?;
    let programs = programs(&s)?;
    let (mut planted, mut seen) = (0, 0);
    for fault in s.station.planted.iter().filter(|fault| fault.check == s.check) {
        let mut facts = s.facts.clone();
        let mut twist = Plant::None;
        let kind = |name: &str| KINDS.iter().find(|kind| format!("{:?}", kind) == name).copied();
        if let (Some(from), Some(to)) = (kind(&fault.change), kind(&fault.to)) {
            twist = Plant::Kind(from, to);
        } else if fault.change == "protection" {
            twist = Plant::Flaw(flaw(&fault.to)?);
        } else if fault.change == "parts" {
            twist = Plant::Part(part_flaw(&fault.to)?);
        } else {
            change(&mut facts, &fault.change, &fault.to)?;
        }
        planted += 1;
        let mut found = 0;
        for program in programs.iter() {
            let mine = ours(&s, &facts, program, twist)?;
            let followers = followers(&s, &facts, program, twist)?;
            let answer = compare(&s, program, &mine, &theirs(&s, program)?, &followers, true)?;
            found += answer.apart.iter().filter(|one| one.known.is_none()).count() as u32;
            if found > s.station.words_apart {
                break;
            }
        }
        if found > s.station.words_apart {
            seen += 1;
        } else {
            println!("  not seen: {} ({} as {})", fault.id, fault.change, fault.to);
        }
    }
    let passed = planted > 0 && seen == planted;
    println!(
        "{}: {} on {}: {} of {} planted faults seen",
        if passed { "PASS" } else { "FAIL" }, s.check, s.facts.id, seen, planted
    );
    Ok(passed)
}

/// Changes one figure of the chip's file, in our model alone.
fn change(facts: &mut Facts, what: &str, to: &str) -> Result<(), String> {
    let Ok(value) = to.parse::<u64>() else { return Err(format!("'{}' is not a kind or a number", to)) };
    match what {
        "priority_bits" => facts.processor.priority_bits = value as u32,
        "interrupts" => facts.processor.interrupts = value as u32,
        "watchdog clock" => {
            for part in facts.parts.iter_mut() {
                match &mut part.kind {
                    PartKind::Independent(slow) | PartKind::Requests(slow) => slow.hertz = value,
                    _ => {}
                }
            }
        }
        _ => return Err(format!("nothing called '{}' to change", what)),
    }
    Ok(())
}
