//! tests/carry.py: `carry TWIN OUT [--quick]` carries the micro-inverter through every station, in order, and ends in
//! the verdict on the trip.
//!
//! TWIN is the built program, and OUT an empty folder. The steps, their lanes, the profiles' lanes and the last word are
//! tests/run.json's `carry`; the stations they serve are bench/stations.json's; the profiles are the pinned limits
//! file's. The firmware is built in this program (//firmware_build), and ngspice runs through //solver:docker; the twin
//! is started through //run. The lanes run beside each other, as the Python's thread pool runs them. The exit code is 0
//! only if every titled station passes and no untitled one fails.

use firmware_build::{build, composed, facts, Asked, Facts};
use fullrun::{run_file, spice, spice_settings, Spice};
use fullrun_core::plan::{read, twin_words, Action, Plan, TwinStep};
use fullrun_core::verdict::all_passed;
use pypath::join;
use std::sync::Mutex;
use std::time::Instant;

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

/// What every step of one run shares.
struct Run {
    twin: String,
    out: String,
    device: String,
    firmware: String,
    spice: Spice,
    facts: Facts,
    spec: spec_core::Spec,
    /// Each titled step, and each untitled step that failed: its title or name, its exit code and its seconds, in the
    /// order they ended.
    results: Mutex<Vec<(String, u64, f64)>>,
}

/// A program's exit code as Python's `returncode` is nonzero: a program killed by a signal has failed.
fn code_of(status: &run::Status) -> u64 {
    match status {
        run::Status::Exited(code) => *code as u64,
        run::Status::Killed(signal) => 128 + *signal as u64,
    }
}

impl Run {
    fn under(&self, folder: &str) -> String {
        join(&self.out, folder)
    }

    fn visit(&self, step: &TwinStep) -> Result<(), String> {
        let began = Instant::now();
        let words = twin_words(step, &self.device, &self.out, &self.firmware);
        let started: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
        let done = match run::run(&self.twin, &started, None, None) {
            Ok(done) => done,
            Err(why) => return Err(format!("FileNotFoundError: {}: {}", self.twin, why)),
        };
        let said = pypath::said(&done.stdout, &done.stderr)?;
        pypath::write_text(&join(&self.under(&step.said_in), &format!("{}.txt", step.name)), &format!("{}\n", said))?;
        let code = code_of(&done.status);
        let seconds = began.elapsed().as_secs_f64();
        match &step.title {
            Some(title) => {
                if let Ok(mut results) = self.results.lock() {
                    results.push((title.clone(), code, seconds));
                }
                let word = if code == 0 { "PASS" } else { "FAIL" };
                println!("{}  {:<22} {:>6} s", word, title, pyjson::fixed(seconds, 0));
            }
            None => {
                if code != 0 {
                    if let Ok(mut results) = self.results.lock() {
                        results.push((step.name.clone(), code, seconds));
                    }
                    println!("FAIL  {}: {}", step.name, pypath::last_chars(&said, 300));
                }
            }
        }
        Ok(())
    }

    fn act(&self, action: &Action) -> Result<(), String> {
        match action {
            Action::Twin(step) => self.visit(step),
            Action::Build { folder } => {
                let asked = Asked::new(&self.facts, &self.twin, &self.under(folder));
                match build(&self.facts, &self.spec, &asked) {
                    Ok(line) => {
                        println!("      (firmware, outside   {})", pyjson::strip(&line));
                        Ok(())
                    }
                    Err(why) => Err(format!("the firmware does not build: {}", pypath::last_chars(&format!("{}\n", why), 2000))),
                }
            }
            Action::Copy { name, from, to } => {
                pypath::make_folder(&self.under(to))?;
                let text = pypath::read_text(&join(&self.under(from), name))?;
                pypath::write_text(&join(&self.under(to), name), &text)
            }
            Action::Solve { folder } => {
                let began = Instant::now();
                let bad = spice(&self.spice, &self.under(folder), false)?;
                if bad != 0 {
                    return Err(format!("CalledProcessError: ngspice gave no answer to {} decks in {}", bad, self.under(folder)));
                }
                println!("      (ngspice, outside    {:>6} s)", pyjson::fixed(began.elapsed().as_secs_f64(), 0));
                Ok(())
            }
        }
    }

    fn all(&self, actions: &[Action]) -> Result<(), String> {
        for action in actions {
            self.act(action)?;
        }
        Ok(())
    }
}

/// The run's last word: the headline with PASS or the failing titles, the first line of one station's words and the
/// line of another's that holds the given text.
fn last_word(run: &Run, plan: &Plan) -> Result<(String, bool), String> {
    let mut failed = Vec::new();
    let mut codes = Vec::new();
    if let Ok(results) = run.results.lock() {
        for (title, code, _) in results.iter() {
            codes.push(*code);
            if *code != 0 {
                failed.push(title.clone());
            }
        }
    }
    let passed = all_passed(&codes);
    let first = pypath::read_text(&join(&run.out, &format!("{}.txt", plan.verdict.first_line_of)))?;
    let Some(trip) = pyjson::splitlines(&first).into_iter().next() else {
        return Err(String::from("IndexError: list index out of range"));
    };
    let other = pypath::read_text(&join(&run.out, &format!("{}.txt", plan.verdict.line_of)))?;
    let mut isle = String::new();
    for line in pyjson::splitlines(&other) {
        if line.contains(plan.verdict.line_with.as_str()) {
            isle = String::from(pyjson::strip(&line));
            break;
        }
    }
    let said = if passed { String::from("PASS") } else { format!("FAIL in {}", failed.join(", ")) };
    // The headline's figure is the limits file's, under its default profile.
    let figure = match run.spec.limit(&plan.verdict.limit, None) {
        Ok(figure) => figure,
        Err(why) => return Err(why.0),
    };
    Ok((format!("\n{}: {}\n  {}\n  {}", plan.verdict.headline_with(figure), said, trip, isle), passed))
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() < 3 {
        stop(String::from("IndexError: list index out of range"));
    }
    let quick = arguments.iter().any(|word| word.as_str() == "--quick");
    let twin = or_stop(pypath::resolve(&arguments[1]));
    let out = or_stop(pypath::resolve(&arguments[2]));
    or_stop(pypath::make_folder(&out));
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => stop(why.0),
    };
    let run_json = or_stop(run_file(&root));
    let Some(design) = run_json.get("carry").and_then(|c| c.get("design")).and_then(|s| s.as_text()) else {
        stop(String::from("tests/run.json's carry has no `design`"));
    };
    // The design's class: its limits, and the list of stations that its class file names.
    let design = join(&root, design);
    let spec = match spec_pinned::load_for(&root, &design, false) {
        Ok(spec) => spec,
        Err(why) => stop(why.0),
    };
    let class = or_stop(classes::Class::read(&root, &spec.class));
    let stations = or_stop(fullrun::json_file(&root, &or_stop(class.need("stations.list"))));
    let plan = or_stop(read(&run_json, &stations, &spec.order, quick));
    let device = or_stop(composed(&spec, &join(&root, &plan.design), &out));
    let run = Run {
        firmware: join(&out, &plan.firmware),
        twin,
        out,
        device,
        spice: or_stop(spice_settings(&root, &run_json)),
        facts: or_stop(facts(&root, Some(design.as_str()))),
        spec,
        results: Mutex::new(Vec::new()),
    };
    or_stop(run.all(&plan.first));
    // None of the lanes needs anything of the others, so they run beside each other.
    let mut faults: Vec<String> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for lane in &plan.lanes {
            let run = &run;
            handles.push(scope.spawn(move || {
                if let Some(folder) = &lane.made {
                    pypath::make_folder(&run.under(folder))?;
                }
                run.all(&lane.actions)
            }));
        }
        for handle in handles {
            match handle.join() {
                Ok(Ok(())) => {}
                Ok(Err(why)) => faults.push(why),
                Err(never) => match never {},
            }
        }
    });
    if let Some(first) = faults.first() {
        stop(first.clone());
    }
    or_stop(run.all(&plan.last));
    let (word, passed) = or_stop(last_word(&run, &plan));
    println!("{}", word);
    std::process::exit(if passed { 0 } else { 1 });
}
