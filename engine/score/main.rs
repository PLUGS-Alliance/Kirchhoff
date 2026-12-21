//! `score HAND_IN OUT [--reference SCORE.json] [--twin PATH] [--workers N]`
//!
//! The command line of `bench/score.py`, in Rattle, which took its place on 21 December 2026: score one hand-in
//! against the pinned specification under its default profile, write OUT/score.json, and print what each station
//! found and the score's line, as score.py printed them. It is the scorer that //ask starts. `grade` takes a hand-in or
//! a whole device file, prints more and writes OUT/grade.json too.

use adapters::{root, solver, specification, whole_path, Disk};
use engine::grade::{config, score, Ask};
use engine::ports::Refused;

fn usage(why: &str) -> ! {
    eprintln!("usage: score [-h] [--reference REFERENCE] [--twin TWIN] [--workers WORKERS] hand_in out");
    eprintln!("score: error: {}", why);
    std::process::exit(2);
}

struct Said {
    hand_in: String,
    out: String,
    reference: Option<String>,
    twin: Option<String>,
    workers: u32,
}

fn read_args() -> Said {
    let args: Vec<String> = std::env::args().collect();
    let mut plain = Vec::new();
    let mut reference = None;
    let mut twin = None;
    let mut workers = 8;
    let mut i = 1;
    while i < args.len() {
        let word = args[i].as_str();
        if word == "--reference" || word == "--twin" || word == "--workers" {
            if i + 1 >= args.len() {
                usage(&format!("argument {}: expected one argument", word));
            }
            let value = args[i + 1].clone();
            if word == "--reference" {
                reference = Some(whole_path(&value));
            } else if word == "--twin" {
                twin = Some(whole_path(&value));
            } else {
                workers = match value.parse::<u32>() {
                    Ok(n) => n,
                    Err(_) => usage(&format!("argument --workers: invalid int value: '{}'", value)),
                };
            }
            i += 2;
            continue;
        }
        if word.starts_with("--") {
            usage(&format!("unrecognized arguments: {}", word));
        }
        plain.push(String::from(word));
        i += 1;
    }
    if plain.len() < 2 {
        usage("the following arguments are required: hand_in, out");
    }
    if plain.len() > 2 {
        usage(&format!("unrecognized arguments: {}", plain[2..].join(" ")));
    }
    Said { hand_in: whole_path(&plain[0]), out: whole_path(&plain[1]), reference, twin, workers }
}

fn run(said: Said) -> Result<(), Refused> {
    let root = root()?;
    let mut disk = Disk::new(&root, true);
    let config = config(&mut disk)?;
    let spec = specification(&mut disk, false)?;
    let twin = match said.twin {
        Some(twin) => twin,
        None => disk.place(&engine::config::need_text(config.adapter("twin")?, &["program"])?),
    };
    let mut builder = engine::builder::Family::read(&mut disk, &config)?;
    let mut ngspice = solver(&disk, &config, &said.out)?;
    let ask = Ask { design: said.hand_in, out: said.out, profile: None, reference: said.reference, stations: None, twin, workers: said.workers };
    score(&mut disk, &spec, &mut builder, &mut ngspice, &config, &ask)?;
    Ok(())
}

fn main() {
    let said = read_args();
    if let Err(Refused(why)) = run(said) {
        eprintln!("refused: {}", why);
        std::process::exit(1);
    }
}
