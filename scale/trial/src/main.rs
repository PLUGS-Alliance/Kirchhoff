//! Times the ways to cut a feeder's run, and says whether each gives the same bits. `scale/README.md` has the results.
//!
//! `trial case FACTS SEED FEEDERS OUT [LONGER]` writes the case that every runner reads, Rattle's and others', on
//! lines LONGER times as long.
//! `trial one CASE SECONDS`, `trial matrix CASE SECONDS`: the first feeder on one thread.
//! `trial step CASE SECONDS THREADS`: in step, meeting once a second.
//! `trial window CASE SECONDS THREADS WIDTH`: by windows, each lateral on its own.
//! `trial many CASE SECONDS THREADS [each]`: every feeder in the case, one to a thread; `each` prints a line for each.
//! `trial law FACTS SECONDS`: how far the whole-number house strays from `home`'s solution.
//! `trial float CASE SECONDS` and `trial float-matrix CASE SECONDS`: the control in floating point.

mod cuts;
mod setup;

use feeder::case::{fold, Case, FOLD_START};
use feeder::float;
use feeder::run::whole;
use std::sync::Arc;
use std::time::Instant;

fn whole_number(args: &Vec<String>, k: usize) -> Result<i64, String> {
    if k >= args.len() {
        return Err(format!("argument {k} is missing"));
    }
    match args[k].parse::<i64>() {
        Ok(x) => Ok(x),
        Err(_) => Err(format!("{} is not a whole number", args[k])),
    }
}

fn load(path: &str) -> Result<Case, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(_) => return Err(format!("cannot read {path}")),
    };
    let mut row = Vec::with_capacity(bytes.len() / 8);
    let mut k = 0;
    while k + 8 <= bytes.len() {
        let mut x = 0u64;
        for b in 0..8 {
            x |= (bytes[k + b] as u64) << (8 * b);
        }
        row.push(x as i64);
        k += 8;
    }
    match Case::from_row(&row) {
        Some(case) => Ok(case),
        None => Err(format!("{path} is not a case")),
    }
}

fn write_case(args: &Vec<String>) -> Result<(), String> {
    if args.len() < 6 {
        return Err(String::from("trial case FACTS SEED FEEDERS OUT"));
    }
    let text = match std::fs::read_to_string(&args[2]) {
        Ok(t) => t,
        Err(_) => return Err(format!("cannot read {}", args[2])),
    };
    let facts = json::parse(&text)?;
    let longer = if args.len() > 6 { whole_number(args, 6)? as f64 } else { 1.0 };
    let case = setup::case(&facts, whole_number(args, 3)? as u64, whole_number(args, 4)? as usize, longer)?;
    let mut bytes = Vec::new();
    let mut digest = FOLD_START;
    for x in case.to_row() {
        digest = fold(digest, x);
        for b in 0..8 {
            bytes.push((x as u64 >> (8 * b)) as u8);
        }
    }
    match std::fs::write(&args[5], &bytes) {
        Ok(()) => {
            println!("case {digest:016x}, {} feeders of {} homes, {} bytes", case.feeders, case.count(), bytes.len());
            Ok(())
        }
        Err(_) => Err(format!("cannot write {}", args[5])),
    }
}

fn act(args: &Vec<String>) -> Result<(), String> {
    if args.len() < 4 {
        return Err(String::from("trial MODE CASE SECONDS ..."));
    }
    let mode = args[1].as_str();
    if mode == "case" {
        return write_case(args);
    }
    if mode == "law" {
        let text = match std::fs::read_to_string(&args[2]) {
            Ok(t) => t,
            Err(_) => return Err(format!("cannot read {}", args[2])),
        };
        let (air, mass) = setup::drift(&json::parse(&text)?, whole_number(args, 3)?)?;
        println!("whole numbers against home's solution after {} s: air {:.5} K, mass {:.5} K", args[3], air, mass);
        return if air.abs() < 0.01 && mass.abs() < 0.01 { Ok(()) } else { Err(String::from("more than 0.01 K apart")) };
    }
    let case = Arc::new(load(&args[2])?);
    let steps = whole_number(args, 3)?;
    let threads = if args.len() > 4 { whole_number(args, 4)? as usize } else { 1 };
    let began = Instant::now();
    let (digest, more) = match mode {
        "one" | "matrix" => {
            let said = whole(&case, 0, steps, mode == "matrix");
            (said.digest, format!("peak {} trough {} low {} high {} trips {}", said.peak, said.trough, said.low, said.high, said.trips))
        }
        "step" => {
            if threads == 0 || case.laterals % threads != 0 {
                return Err(format!("{} laterals can't be shared evenly by {threads}", case.laterals));
            }
            (cuts::in_step(&case, 0, steps, threads), format!("meetings {steps}"))
        }
        "window" => {
            let width = whole_number(args, 5)?;
            let (digest, t) = cuts::by_windows(&case, 0, steps, threads, width);
            (digest, format!("windows {} rounds {} most {} runs {} bytes {}", t.windows, t.rounds, t.most, t.runs, t.bytes))
        }
        "many" => {
            let all = cuts::many(&case, steps, threads);
            let mut d = FOLD_START;
            for (f, said) in all.iter().enumerate() {
                d = fold(d, said.digest as i64);
                if args.len() > 5 {
                    println!("feeder {f} {:016x} peak {} trough {} low {} high {} trips {} joules {}", said.digest, said.peak, said.trough, said.low, said.high, said.trips, said.joules);
                }
            }
            (d, format!("feeders {}", all.len()))
        }
        "float" => (float::whole(&case, 0, steps, false), String::new()),
        "float-matrix" => (float::whole(&case, 0, steps, true), String::new()),
        _ => return Err(format!("no mode {mode}")),
    };
    let ms = began.elapsed().as_millis();
    println!("{mode} threads {threads} seconds {steps} ms {ms} digest {digest:016x} {more}");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Err(why) = act(&args) {
        eprintln!("trial: {why}");
        std::process::exit(2);
    }
}
