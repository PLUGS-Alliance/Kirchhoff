//! Checks the home crate against GridLAB-D, which it was ported from.
//!
//! The station's file, `stations/home-gridlabd.json`, names the cases, the houses and weather they use, the limits
//! and the planted faults. This program holds none of them.
//!
//! `homecheck cases STATION` lists the station's cases.
//! `homecheck files STATION CASE` lists the files the case rests on, from the repository's root, for a stamp.
//! `homecheck literals STATION ALLOWED SOURCE...` refuses a number in the source that is a figure of the data files,
//! unless `ALLOWED` gives the reason it belongs to the method.
//! `homecheck deck STATION CASE OUT` writes the case as GridLAB-D's model, `OUT/house.glm`, with its weather file:
//! `OUT/outdoor.csv`, or `OUT/weather.tmy3` for a case the sun reaches.
//! A runner outside starts GridLAB-D on it, since Rattle can't start a process (`home/run.py`).
//! `homecheck judge STATION CASE OUT` runs the same case in Rattle, reads what GridLAB-D wrote, and judges the
//! difference against the station's limits. It writes `OUT/verdict.json` and says pass or fail in its exit code: 0 for
//! a pass, 1 for a fail, 2 if it couldn't judge.
//! `homecheck planted STATION CASE OUT` plants the station's faults in the port's copy of the case, one at a time,
//! against the same answer from GridLAB-D, and passes only if the judge refuses every one.
//!
//! `homecheck year STATION CASE FILM DEVICE PLACE OUT` writes the case's hours for the film, with what the device would send.
//!
//! The limits were set before the first comparison was run, and they are not to be widened to make a case pass.

mod case;
mod epw;
mod figure;
mod glm;
mod judge;
mod literals;
mod place;
mod tmy3;
mod year;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "cases" {
        match case::cases(&args[2]) {
            Ok(ids) => {
                for id in ids.iter() {
                    println!("{}", id);
                }
                std::process::exit(0);
            }
            Err(e) => {
                println!("homecheck: {}", e);
                std::process::exit(2);
            }
        }
    }
    if args.len() >= 5 && args[1] == "literals" {
        let mut sources: Vec<String> = Vec::new();
        let mut k = 4;
        while k < args.len() {
            sources.push(args[k].clone());
            k += 1;
        }
        match literals::check(&args[2], &args[3], &sources) {
            Ok(true) => std::process::exit(0),
            Ok(false) => std::process::exit(1),
            Err(e) => {
                println!("homecheck: {}", e);
                std::process::exit(2);
            }
        }
    }
    if args.len() == 4 && args[1] == "files" {
        match case::read(&args[2], &args[3]) {
            Ok(found) => {
                for f in found.files.iter() {
                    println!("{}", f);
                }
                std::process::exit(0);
            }
            Err(e) => {
                println!("homecheck: {}", e);
                std::process::exit(2);
            }
        }
    }
    if args.len() == 8 && args[1] == "year" {
        match case::read(&args[2], &args[3]).and_then(|found| year::write(&found, &args[4], &args[5], &args[6], &args[7])) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                println!("homecheck: {}", e);
                std::process::exit(2);
            }
        }
    }
    if args.len() != 5 {
        println!("usage: homecheck cases STATION | homecheck deck|judge|planted STATION CASE OUT | homecheck year STATION CASE FILM DEVICE PLACE OUT");
        std::process::exit(2);
    }
    let found = match case::read(&args[2], &args[3]) {
        Ok(c) => c,
        Err(e) => {
            println!("homecheck: {}", e);
            std::process::exit(2);
        }
    };
    let done = match args[1].as_str() {
        "deck" => glm::write(&found, &args[4]).map(|_| true),
        "judge" => judge::judge(&found, &args[4]),
        "planted" => judge::planted(&found, &args[4]),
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
