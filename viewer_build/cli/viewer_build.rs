//! `viewer_build DEVICE.json RESULTS_DIR OUT.html [--check] [--sheets DIR] [--commit TEXT]`: viewer/build.py's command
//! line, in Rattle. The world is //viewer_build:disk's; the decisions are the core's.

use disk::{absolute, Disk};
use pyjson::args::{self, Count, Kind, Optional, Positional, Read};
use viewer_build::page;

const USAGE: &str = "usage: build.py [-h] [--check] [--sheets SHEETS] [--commit COMMIT] device results out";

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let positionals = [
        Positional { name: "device", count: Count::One, choices: &[], kind: Kind::Text },
        Positional { name: "results", count: Count::One, choices: &[], kind: Kind::Text },
        Positional { name: "out", count: Count::One, choices: &[], kind: Kind::Text },
    ];
    let options = [
        Optional { name: "--check", count: Count::Flag, required: false, kind: Kind::Text },
        Optional { name: "--sheets", count: Count::One, required: false, kind: Kind::Text },
        Optional { name: "--commit", count: Count::One, required: false, kind: Kind::Text },
    ];
    let given = match args::read(&positionals, &options, &words) {
        Read::Given(g) => g,
        Read::Help => {
            println!("{}", USAGE);
            println!();
            println!("Makes the viewer: one HTML file that shows a device's board, its schematic, what the stations said, and the board in 3D.");
            return;
        }
        Read::Wrong(why) => {
            eprintln!("{}", USAGE);
            eprintln!("build.py: error: {}", why);
            std::process::exit(2);
        }
    };
    let root = match spec_pinned::root() {
        Ok(r) => r,
        Err(spec_core::Refused(why)) => {
            eprintln!("refused: {}", why);
            std::process::exit(1);
        }
    };
    let device = absolute(given.positional(0).unwrap_or(""));
    let results = absolute(given.positional(1).unwrap_or(""));
    let out_named = String::from(given.positional(2).unwrap_or(""));
    let out = absolute(&out_named);
    let sheets = given.word(1).map(absolute);
    let commit = given.word(2).map(String::from);
    let mut disk = Disk::new(&root);
    if given.option(0).is_some() {
        match page::check(&mut disk, &root, &device, &results, &out, sheets.as_deref()) {
            Ok(None) => println!("{} is in step with its inputs", out_named),
            Ok(Some(fault)) => {
                println!("out of step: {}", fault);
                std::process::exit(1);
            }
            Err(why) => {
                eprintln!("refused: {}", why);
                std::process::exit(1);
            }
        }
        return;
    }
    let made = match page::make(&mut disk, &root, &device, &results, sheets.as_deref(), commit.as_deref()) {
        Ok(m) => m,
        Err(why) => {
            eprintln!("refused: {}", why);
            std::process::exit(1);
        }
    };
    if let Err(why) = std::fs::write(&out, made.page.as_bytes()) {
        eprintln!("refused: {} can't be written: {}", out_named, why);
        std::process::exit(1);
    }
    for line in page::summary(&out_named, &made) {
        println!("{}", line);
    }
}
