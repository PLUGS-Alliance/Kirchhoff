//! `firmware_planted TWIN CORTEXCHECK OUT [PART OF A NAME]` plants faults in the firmware, one at a time, and looks
//! whether the stations refuse them. It was tests/firmware.py, which had no CORTEXCHECK.
//!
//! Each case of tests/firmware-faults.json is a change to the program's source, to how it is built, or to what stands
//! on the board around the chip. The changed program is built for the chip in this program (//firmware_build) and runs
//! on two models of the chip: for two seconds on the crate cortex (//cortexcheck), and in the firmware station on chip/.
//! If neither finds a fault, the quick trip station runs. Ten builds
//! and first stations run at once, and two trips, as the Python's two thread pools run them. It prints a line for each
//! case in order and writes OUT/firmware-planted.json. The exit code is 1 if a fault was missed or a sound change
//! refused.

use firmware_build::{build, composed, facts, Asked, Facts};
use firmware_planted_core::{both, build_refused, change, chosen, line, planted, record, station_refused, summary, Case, Planted};
use pypath::join;
use std::sync::Mutex;
use std::time::Duration;

fn stop(why: String) -> ! {
    eprintln!("{}", why);
    std::process::exit(1)
}

fn or_stop<T>(done: Result<T, String>) -> T {
    match done {
        Ok(value) => value,
        Err(why) => stop(why),
    }
}

/// What every trial shares.
struct Trials {
    root: String,
    twin: String,
    cortex: String,
    out: String,
    /// The design composed with the specification, as text.
    device: String,
    planted: Planted,
    facts: Facts,
    spec: spec_core::Spec,
}

impl Trials {
    fn folder(&self, k: usize) -> String {
        join(&self.out, &format!("trial-{}", k))
    }

    /// Whether the changed program is refused by its build or by the first station, and by what. `Err` stops the run.
    fn trial(&self, k: usize, case: &Case) -> Result<Option<String>, String> {
        let out = self.folder(k);
        pypath::remove_tree(&out);
        let source = join(&out, "changed");
        let device = join(&out, "device.json");
        let board = join(&out, "board.json");
        pypath::copy_tree(&join(&self.root, &self.planted.source), &source)?;
        let mut text = self.device.clone();
        if let Some((old, new)) = &case.device {
            text = change(&text, old, new, &case.name)?;
        }
        pypath::write_text(&device, &text)?;
        // What is there in truth can differ from what the program was made for.
        let on_board = match &case.board {
            Some((old, new)) => change(&text, old, new, &case.name)?,
            None => text.clone(),
        };
        pypath::write_text(&board, &on_board)?;
        let mut asked = Asked::new(&self.facts, &self.twin, &out);
        asked.source = source.clone();
        asked.device = device.clone();
        asked.level = match &case.level {
            Some(level) => level.clone(),
            None => self.planted.level.clone(),
        };
        for (file, old, new) in &case.edits {
            if file.as_str() == self.planted.settings.as_str() {
                asked.settings.push((old.clone(), new.clone()));
            } else {
                let path = join(&source, file);
                let read = pypath::read_text(&path)?;
                pypath::write_text(&path, &change(&read, old, new, &case.name)?)?;
            }
        }
        match build(&self.facts, &self.spec, &asked) {
            Ok(_) => Ok(both(self.look(&out, &self.planted.first)?, self.start(&out)?)),
            // The build's message is what build.py writes to standard error, with its newline.
            Err(why) => Ok(Some(build_refused(&case.name, &format!("{}\n", why))?)),
        }
    }

    /// Whether a station of the twin refuses the program in this folder, and why.
    fn look(&self, out: &str, station: &str) -> Result<Option<String>, String> {
        let words = [join(out, "board.json"), String::from(station), join(out, station), String::from(out)];
        self.ask(&self.twin, None, station, &words)
    }

    /// Whether the program in this folder fails to start on the crate cortex, and why.
    fn start(&self, out: &str) -> Result<Option<String>, String> {
        let station = join(&self.root, &self.planted.start);
        self.ask(&self.cortex, Some(&self.root), "cortex", &[String::from("firmware"), station, String::from(out), join(out, "board.json")])
    }

    fn ask(&self, program: &str, folder: Option<&str>, station: &str, words: &[String]) -> Result<Option<String>, String> {
        let started: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
        let done = match run::run(program, &started, folder, None) {
            Ok(done) => done,
            Err(why) => return Err(format!("FileNotFoundError: {}: {}", program, why)),
        };
        if done.succeeded() {
            return Ok(None);
        }
        let mut said = pypath::decoded(&done.stdout)?;
        said.push_str(&pypath::decoded(&done.stderr)?);
        Ok(Some(station_refused(station, &said)))
    }
}

/// Work handed out in order to a fixed number of threads, as a thread pool hands it out.
struct Queue {
    next: Mutex<usize>,
}

impl Queue {
    fn take(&self, count: usize) -> Option<usize> {
        let Ok(mut next) = self.next.lock() else {
            return None;
        };
        if *next >= count {
            return None;
        }
        let k = *next;
        *next += 1;
        Some(k)
    }
}

/// Each case's end, as it comes: `None` while it runs. A wait looks again every fifth of a second: a case takes
/// minutes.
struct Board {
    ends: Mutex<Vec<Option<Result<Option<String>, String>>>>,
}

impl Board {
    fn put(&self, k: usize, end: Result<Option<String>, String>) {
        if let Ok(mut ends) = self.ends.lock() {
            ends[k] = Some(end);
        }
    }

    fn wait(&self, k: usize) -> Result<Option<String>, String> {
        loop {
            match self.ends.lock() {
                Ok(ends) => {
                    if let Some(end) = &ends[k] {
                        return end.clone();
                    }
                }
                Err(_) => return Err(String::from("a lock was poisoned")),
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

fn empty(count: usize) -> Vec<Option<Result<Option<String>, String>>> {
    let mut out = Vec::new();
    while out.len() < count {
        out.push(None);
    }
    out
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() < 4 {
        stop(String::from("usage: firmware_planted TWIN CORTEXCHECK OUT [PART OF A NAME]"));
    }
    let twin = or_stop(pypath::resolve(&arguments[1]));
    let cortex = or_stop(pypath::resolve(&arguments[2]));
    let out = or_stop(pypath::resolve(&arguments[3]));
    let only = match arguments.get(4) {
        Some(word) => word.clone(),
        None => String::new(),
    };
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => stop(why.0),
    };
    let read = or_stop(pypath::read_text(&join(&root, "tests/firmware-faults.json")));
    let value = match pyjson::loads(&read) {
        Ok(value) => value,
        Err(why) => stop(format!("tests/firmware-faults.json: {}", why.text())),
    };
    let planted = or_stop(planted(&value));
    let spec = match spec_pinned::load_for(&root, &join(&root, &planted.design), false) {
        Ok(spec) => spec,
        Err(why) => stop(why.0),
    };
    // The design with the specification's rules beside it: the twin reads its limits from the file it is given.
    let device_path = or_stop(composed(&spec, &join(&root, &planted.design), &join(&root, &planted.composed)));
    let device = or_stop(pypath::read_text(&device_path));
    let cases = chosen(&planted, &only);
    let build = or_stop(facts(&root, Some(join(&root, &planted.design).as_str())));
    let trials = Trials { facts: build, root, twin, cortex, out, device, planted, spec };
    let count = cases.len();
    let first = Board { ends: Mutex::new(empty(count)) };
    let second = Board { ends: Mutex::new(empty(count)) };
    let builds = Queue { next: Mutex::new(0) };
    let trips = Queue { next: Mutex::new(0) };
    let mut ended: Vec<(Case, Option<String>)> = Vec::new();
    let mut fault: Option<String> = None;
    std::thread::scope(|scope| {
        let (trials, cases, first, second, builds, trips) = (&trials, &cases, &first, &second, &builds, &trips);
        let mut k = 0;
        while k < trials.planted.first_workers {
            scope.spawn(move || {
                while let Some(i) = builds.take(count) {
                    first.put(i, trials.trial(i, &cases[i]));
                }
            });
            k += 1;
        }
        let mut k = 0;
        while k < trials.planted.then_workers {
            scope.spawn(move || {
                while let Some(i) = trips.take(count) {
                    let end = match first.wait(i) {
                        Ok(None) => trials.look(&trials.folder(i), &trials.planted.then),
                        other => other,
                    };
                    second.put(i, end);
                }
            });
            k += 1;
        }
        // The lines come in the cases' order, each as soon as its case has ended.
        let mut i = 0;
        while i < count && fault.is_none() {
            match second.wait(i) {
                Ok(why) => {
                    println!("{}", line(&cases[i], &why));
                    ended.push((cases[i].clone(), why));
                }
                Err(why) => fault = Some(why),
            }
            i += 1;
        }
    });
    if let Some(why) = fault {
        stop(why);
    }
    let mut pairs = Vec::new();
    for (one, why) in &ended {
        pairs.push((one.faulty, why.is_some()));
    }
    // (faulty, sound, missed, false alarms): proved in //spoil/core's tally.
    let (faults, sound, missed, alarms) = spoil_core::tally::tally(&pairs);
    or_stop(pypath::write_text(&join(&trials.out, "firmware-planted.json"), &record(&ended, faults, missed, sound, alarms)));
    println!("{}", summary(faults, missed, sound, alarms));
    std::process::exit(if missed != 0 || alarms != 0 { 1 } else { 0 });
}
