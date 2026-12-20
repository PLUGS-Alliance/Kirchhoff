//! The twin: carries one device through every room, from one device file.
//!
//! `twin DEVICE.json ROOM [OUT]` runs one room, writes what it found to the folder `OUT`, and prints it in short. The
//! answer is in the exit code: 0 for a pass, 1 for a fail, 2 if the room couldn't work.

mod answer;
mod build;
mod circuit;
mod draw;
mod factory;
mod heat;
mod plan;
mod rig;
mod trip;
mod verdict;

use device::Device;

fn room(device: &Device, name: &str, out: &str) -> Result<bool, String> {
    match name {
        "schematic" => draw::room(device, out),
        "board" => build::room(device, out, &vec![19]),
        "board-search" => build::room(device, out, &build::span(1, 60)),
        "board-cool" => build::cooled(device, out),
        "board-judge" => build::judged(out),
        "kicad" => build::kicad(out),
        "factory" => factory::room(device, out),
        "factory-planted" => factory::planted(device, out),
        "circuit" => answer::room(device, out, false),
        "circuit-short" => answer::room(device, out, true),
        "circuit-decks" => circuit::write(device, out, false),
        "circuit-decks-short" => circuit::write(device, out, true),
        "heat" => heat::room(device, out),
        "heat-planted" => heat::planted(device, out),
        "heat-deck" => heat::deck(device, out),
        "heat-answer" => heat::answer(device, out),
        "trip" => trip::room(device, out, 10000),
        "trip-quick" => trip::room(device, out, 1000),
        "trip-planted" => trip::planted(device, out),
        _ => Err(format!("there is no room {}", name)),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: twin DEVICE.json ROOM [OUT]");
        std::process::exit(2);
    }
    let out = if args.len() > 3 { args[3].clone() } else { String::from("out") };
    let text = match std::fs::read_to_string(&args[1]) {
        Ok(text) => text,
        Err(_) => {
            eprintln!("twin: couldn't read {}", args[1]);
            std::process::exit(2);
        }
    };
    let result = match Device::parse(&text) {
        Ok(device) => match device.check() {
            Ok(_) => room(&device, &args[2], &out),
            Err(faults) => Err(faults.join("\n")),
        },
        Err(fault) => Err(fault),
    };
    match result {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(fault) => {
            eprintln!("twin: {}", fault);
            std::process::exit(2);
        }
    }
}
