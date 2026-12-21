//! `papers_build DEVICE.json RESULTS_DIR [--check]`: papers/build.py's command line, in Rattle. It writes box.svg,
//! label.svg, declaration.md, guide.md and box.json to RESULTS_DIR/papers, or with --check says whether they are there
//! already. The world is //viewer_build:disk's; the decisions are the core's.

use disk::{absolute, Disk};

fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let mut words = Vec::new();
    let mut check = false;
    for w in &all {
        if w.starts_with("--") {
            check = check || w.as_str() == "--check";
        } else {
            words.push(w.clone());
        }
    }
    if words.len() < 2 {
        eprintln!("usage: papers_build DEVICE.json RESULTS_DIR [--check]");
        std::process::exit(1);
    }
    let root = match spec_pinned::root() {
        Ok(r) => r,
        Err(spec_core::Refused(why)) => {
            eprintln!("refused: {}", why);
            std::process::exit(1);
        }
    };
    let mut disk = Disk::new(&root);
    let papers = match papers_build::make(&mut disk, &root, &absolute(&words[0]), &absolute(&words[1])) {
        Ok(p) => p,
        Err(why) => {
            // SystemExit with a message: the message on stderr, and 1.
            eprintln!("{}", why);
            std::process::exit(1);
        }
    };
    if check {
        match papers_build::stale(&mut disk, &papers) {
            Ok(names) if names.is_empty() => std::process::exit(0),
            Ok(names) => {
                eprintln!("out of step: {}", names.join(", "));
                std::process::exit(1);
            }
            Err(why) => {
                eprintln!("{}", why);
                std::process::exit(1);
            }
        }
    }
    // folder.mkdir(exist_ok=True): the results' folder has to be there already.
    if std::fs::metadata(&papers.folder).is_err() {
        if let Err(why) = std::fs::create_dir(&papers.folder) {
            eprintln!("{} can't be made: {}", papers.folder, why);
            std::process::exit(1);
        }
    }
    for (name, text) in &papers.files {
        let at = format!("{}/{}", papers.folder, name);
        if let Err(why) = std::fs::write(&at, text.as_bytes()) {
            eprintln!("{} can't be written: {}", at, why);
            std::process::exit(1);
        }
    }
    println!("{}", pyjson::dumps(&papers.found));
}
