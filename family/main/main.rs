//! `build HAND-IN.json OUT.json [ROOT]`: builds a hand-in of the family into a device file.
//! `build --derive DEVICE.json OUT.json [ROOT]`: writes a device file whose sums follow from its parts.
//!
//! It writes the device file to OUT.json and exits with 0, or prints each refusal on a line of its own and exits with 1.
//! It exits with 2 if it can't read its files. ROOT is the repository's folder, where `bench/family.json` is; without
//! it, the folder that `bazel run` was called from, or else the current one. A hand-in may be the design alone, or a
//! result of the Bench that holds it under `design`.
//!
//! This is the file adapter: it reads the files and hands them to the builder's core, which reads nothing itself.

use family::{build, derive, Given, Refused};
use json::Json;

fn read(root: &str, path: &str) -> Json {
    let whole = if path.starts_with('/') { String::from(path) } else { format!("{}/{}", root, path) };
    let text = match std::fs::read_to_string(&whole) {
        Ok(text) => text,
        Err(_) => {
            eprintln!("build: couldn't read {}", whole);
            std::process::exit(2);
        }
    };
    match json::parse(&text) {
        Ok(value) => value,
        Err(fault) => {
            eprintln!("build: {}: {}", whole, fault);
            std::process::exit(2);
        }
    }
}

fn write(device: &Json, path: &str) {
    let mut out = String::new();
    device.write(&mut out);
    out.push('\n');
    if std::fs::write(path, out).is_err() {
        eprintln!("build: couldn't write {}", path);
        std::process::exit(2);
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().collect();
    let derive_only = args.len() > 1 && args[1].as_str() == "--derive";
    if derive_only {
        args.remove(1);
    }
    if args.len() < 3 {
        eprintln!("usage: build [--derive] HAND-IN.json OUT.json [ROOT]");
        std::process::exit(2);
    }
    let root = if args.len() > 3 {
        args[3].clone()
    } else {
        match std::env::var("BUILD_WORKSPACE_DIRECTORY") {
            Ok(folder) => folder,
            Err(_) => String::from("."),
        }
    };
    let family = read(root.as_str(), "bench/family.json");
    let reference = match family.get("reference") {
        Some(Json::Text(path)) => read(root.as_str(), path.as_str()),
        _ => {
            eprintln!("build: bench/family.json names no reference device");
            std::process::exit(2);
        }
    };
    let given = Given {
        family,
        kinds: read(root.as_str(), "bench/kinds.json"),
        pins: read(root.as_str(), "family/pins.json"),
        catalogue: match read(root.as_str(), "bench/catalogue/parts.json").get("parts") {
            Some(parts) => parts.clone(),
            None => {
                eprintln!("build: the catalogue has no parts");
                std::process::exit(2);
            }
        },
        reference,
    };
    let data = match given.read() {
        Ok(data) => data,
        Err(fault) => {
            eprintln!("build: {}", fault);
            std::process::exit(2);
        }
    };
    let said = read(".", args[1].as_str());
    if derive_only {
        match derive(&said, &data) {
            Ok(device) => write(&device, args[2].as_str()),
            Err(fault) => {
                eprintln!("build: {}", fault);
                std::process::exit(2);
            }
        }
        return;
    }
    let hand_in = match said.get("design") {
        Some(design) if matches!(design, Json::Object(_)) => design.clone(),
        _ => said,
    };
    match build(&data, &hand_in) {
        Ok(device) => write(&device, args[2].as_str()),
        Err(Refused::Wrong(faults)) => {
            for fault in faults {
                println!("{}", fault);
            }
            std::process::exit(1);
        }
        Err(Refused::Broken(fault)) => {
            eprintln!("build: {}", fault);
            std::process::exit(2);
        }
    }
}
