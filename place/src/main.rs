//! The Bench's stages 6 to 10, the device in place, in Rattle: the house, the neighbourhood, the city, the province and
//! the country. It runs as `python3 stages/run.py --only 6 7 8 9 10` does and writes the same files.
//!
//! `place [--quick] [--only N ...] [--seed 7] [--out results/stages] [--root .]`
//!
//! Each stage reads its facts from `places/<id>.json` and its pool from `stages/pool/`, draws from the Draw port (the
//! crate `draw`, xoshiro256** seeded by SplitMix64), and writes `results/stages/NN-name/`: one JSON-lines file for each
//! part, `predictions.json` with its hash, and `summary.json`. The exit code is 0 when no stage fails.

#![targets("x86_64-linux")]

mod arr;
mod common;
mod csv;
mod place;
mod s06;
mod s07;
mod s08;
mod s09;
mod s10;
mod sha;
mod value;

#[cfg(test)]
mod tests;

use std::time::{SystemTime, UNIX_EPOCH};

fn seconds() -> f64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs_f64(),
        Err(_) => 0.0,
    }
}

fn usage() -> ! {
    eprintln!("usage: place [--quick] [--only N ...] [--seed 7] [--out results/stages] [--root .]");
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut quick = false;
    let mut only: Vec<i64> = Vec::new();
    let mut seed: u64 = 7;
    let mut root = String::from(".");
    let mut out: Option<String> = None;
    let mut k = 1;
    while k < args.len() {
        let arg = args[k].as_str();
        if arg == "--quick" {
            quick = true;
        } else if arg == "--only" {
            while k + 1 < args.len() && !args[k + 1].starts_with("--") {
                k += 1;
                match args[k].parse::<i64>() {
                    Ok(n) => only.push(n),
                    Err(_) => usage(),
                }
            }
        } else if arg == "--seed" && k + 1 < args.len() {
            k += 1;
            seed = match args[k].parse::<u64>() {
                Ok(n) => n,
                Err(_) => usage(),
            };
        } else if arg == "--out" && k + 1 < args.len() {
            k += 1;
            out = Some(args[k].clone());
        } else if arg == "--root" && k + 1 < args.len() {
            k += 1;
            root = args[k].clone();
        } else {
            usage();
        }
        k += 1;
    }
    let out = match out {
        Some(path) => path,
        None => format!("{}/results/stages", root),
    };
    let ctx = common::Context::new(&root, &out, quick, seed);
    let mut failed = false;
    for n in 6..11 {
        if only.len() > 0 && !only.contains(&n) {
            continue;
        }
        let began = seconds();
        let row = match n {
            6 => s06::run(&ctx),
            7 => s07::run(&ctx),
            8 => s08::run(&ctx),
            9 => s09::run(&ctx),
            _ => s10::run(&ctx),
        };
        let took = value::round_to(seconds() - began, 1);
        let verdict = row.at("verdict").text();
        if verdict == "fail" {
            failed = true;
        }
        let score = match row.get("score") {
            Some(Value::Null) | None => String::new(),
            Some(v) => value::fixed(v.num(), 3),
        };
        println!("{:2}  {:38} {:12} {:>6}  {:6.1} s", n, row.at("title").text(), verdict, score, took);
    }
    std::process::exit(if failed { 1 } else { 0 });
}

use value::Value;
