//! Checks the home crate against GridLAB-D, which it was ported from.
//!
//! `homecheck deck CASE.json OUT` writes the case as GridLAB-D's model, `OUT/house.glm`, with its weather file.
//! A runner outside starts GridLAB-D on it, since Rattle can't start a process (`home/run.py`).
//! `homecheck judge CASE.json OUT` runs the same case in Rattle, reads what GridLAB-D wrote, and judges the
//! difference against the limits below. It writes `OUT/verdict.json` and says pass or fail in its exit code: 0 for a
//! pass, 1 for a fail, 2 if it couldn't judge.
//!
//! `homecheck planted CASE.json OUT` plants small faults in the port's copy of the case, one at a time, against the
//! same answer from GridLAB-D, and passes only if the judge refuses every one.
//!
//! The limits were set before the first comparison was run, and they are not to be widened to make a case pass.

mod case;
mod glm;
mod judge;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        println!("usage: homecheck deck|judge|planted CASE.json OUT");
        std::process::exit(2);
    }
    let found = match case::read(&args[2]) {
        Ok(c) => c,
        Err(e) => {
            println!("homecheck: {}", e);
            std::process::exit(2);
        }
    };
    let done = match args[1].as_str() {
        "deck" => glm::write(&found, &args[3]).map(|_| true),
        "judge" => judge::judge(&found, &args[3]),
        "planted" => judge::planted(&found, &args[3]),
        other => Err(format!("no step {}", other)),
    };
    match done {
        Ok(true) => std::process::exit(0),
        Ok(false) => std::process::exit(1),
        Err(e) => {
            println!("homecheck: {}", e);
            std::process::exit(2);
        }
    }
}
