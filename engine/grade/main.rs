//! `grade DESIGN OUT [--profile NAME] [--reference SCORE.json] [--stations a,b] [--twin PATH] [--workers N] [--strict]`
//! `grade --list`
//!
//! The command line of `bench/grade.py`, in Rattle: grade one design (a hand-in or a whole device file) against the
//! pinned specification under one profile, write OUT/grade.json, and print a line of what it found. `--list` prints
//! the specification, its profiles and the stations.

use engine::grade::{config, grade, listing, Ask};
use engine::ports::Refused;
use engine::pyjson;
use adapters::{root, solver, specification, specification_for, whole_path, Disk};
use json::Json;

struct Said {
    design: Option<String>,
    out: Option<String>,
    profile: Option<String>,
    reference: Option<String>,
    stations: Option<Vec<String>>,
    twin: Option<String>,
    workers: u32,
    strict: bool,
    list: bool,
}

fn usage(why: &str) -> ! {
    eprintln!("usage: grade [-h] [--profile PROFILE] [--reference REFERENCE] [--stations STATIONS] [--twin TWIN] [--workers WORKERS] [--strict] [--list] [design] [out]");
    eprintln!("grade: error: {}", why);
    std::process::exit(2);
}

fn read_args() -> Said {
    let args: Vec<String> = std::env::args().collect();
    let mut said = Said { design: None, out: None, profile: None, reference: None, stations: None, twin: None, workers: 8, strict: false, list: false };
    let mut i = 1;
    while i < args.len() {
        let word = args[i].as_str();
        let wants = |i: usize| -> String {
            if i + 1 >= args.len() {
                usage(&format!("argument {}: expected one argument", word));
            }
            args[i + 1].clone()
        };
        match word {
            "--list" => said.list = true,
            "--strict" => said.strict = true,
            "--profile" => {
                said.profile = Some(wants(i));
                i += 1;
            }
            "--reference" => {
                said.reference = Some(whole_path(&wants(i)));
                i += 1;
            }
            "--stations" => {
                let mut names = Vec::new();
                for name in wants(i).split(',') {
                    names.push(String::from(name));
                }
                said.stations = Some(names);
                i += 1;
            }
            "--twin" => {
                said.twin = Some(whole_path(&wants(i)));
                i += 1;
            }
            "--workers" => {
                said.workers = match wants(i).parse::<u32>() {
                    Ok(n) => n,
                    Err(_) => usage(&format!("argument --workers: invalid int value: '{}'", args[i + 1])),
                };
                i += 1;
            }
            _ => {
                if word.starts_with("--") {
                    usage(&format!("unrecognized arguments: {}", word));
                }
                if said.design.is_none() {
                    said.design = Some(whole_path(word));
                } else if said.out.is_none() {
                    said.out = Some(whole_path(word));
                } else {
                    usage(&format!("unrecognized arguments: {}", word));
                }
            }
        }
        i += 1;
    }
    said
}

fn run(said: Said) -> Result<(), Refused> {
    let root = root()?;
    let mut disk = Disk::new(&root, true);
    let config = config(&mut disk)?;
    let spec = match &said.design {
        Some(design) => specification_for(&mut disk, design, said.strict)?,
        None => specification(&mut disk, said.strict)?,
    };
    if said.list {
        for line in listing(&mut disk, &spec, &config)? {
            println!("{}", line);
        }
        return Ok(());
    }
    let (Some(design), Some(out)) = (said.design, said.out) else {
        usage("DESIGN and OUT, or --list");
    };
    let twin = match said.twin {
        Some(twin) => twin,
        None => disk.place(&config::need_text(config.adapter("twin")?, &["program"])?),
    };
    let mut builder = engine::builder::Family::read(&mut disk, &config)?;
    let mut ngspice = solver(&disk, &config, &out)?;
    let ask = Ask { design, out, profile: said.profile, reference: said.reference, stations: said.stations, twin, workers: said.workers };
    let result = grade(&mut disk, &spec, &mut builder, &mut ngspice, &config, &ask)?;
    let mut line = Vec::new();
    for key in ["name", "kind", "verdict", "score", "ranked", "failed", "failed_stations", "profile", "specification"] {
        line.push((String::from(key), match result.get(key) {
            Some(value) => value.clone(),
            None => Json::Null,
        }));
    }
    println!("{}", pyjson::dumps(&Json::Object(line), None, false, false));
    Ok(())
}

use engine::config;

fn main() {
    let said = read_args();
    if let Err(Refused(why)) = run(said) {
        eprintln!("refused: {}", why);
        std::process::exit(1);
    }
}
