//! The twin: carries one device through every room, from one device file.
//!
//! `twin DEVICE.json ROOM [OUT [FIRMWARE]]` runs one room, writes what it found to the folder `OUT`, and prints it in
//! short. The answer is in the exit code: 0 for a pass, 1 for a fail, 2 if the room couldn't work. `FIRMWARE` is a folder
//! that `firmware/build.py` made. With it, the chip with that program gives the orders in the rig. Without it, the control
//! code does, as Rattle compiles it for this computer.

mod answer;
mod build;
mod circuit;
mod draw;
mod factory;
mod findings;
mod firmware;
mod heat;
mod more;
mod plan;
mod relay;
mod rig;
mod soc;
mod trip;
mod verdict;

use device::Device;
use crate::verdict::Kind;

fn room(device: &Device, name: &str, out: &str, firmware: &str) -> Result<bool, String> {
    match name {
        "schematic" => draw::room(device, out),
        "board" => build::room(device, out, &vec![build::seed(device)?], 4000, 24, 1),
        "board-search" => build::room(device, out, &build::span(1, 200), 900, 3, 2),
        "board-cool" => build::cooled(device, out),
        "board-judge" => build::judged(out),
        "kicad" => build::kicad(out),
        "factory" => factory::room(device, out),
        "factory-planted" => factory::planted(device, out),
        "circuit" => answer::room(device, out, false, firmware),
        "circuit-short" => answer::room(device, out, true, firmware),
        "circuit-decks" => circuit::write(device, out, false, firmware),
        "circuit-decks-short" => circuit::write(device, out, true, firmware),
        "heat" => heat::room(device, out),
        "heat-planted" => heat::planted(device, out),
        "heat-deck" => heat::deck(device, out),
        "heat-answer" => heat::answer(device, out),
        "firmware-settings" => firmware::settings(device, out),
        "firmware-boot" => firmware::boot(device, firmware),
        "firmware" => firmware::room(device, out, firmware),
        "relay" => asked(relay::room(device, out, 400, firmware), out, "relay"),
        "relay-quick" => asked(relay::room(device, out, 80, firmware), out, "relay"),
        "trip" => trip::room(device, out, 10000, firmware),
        "trip-quick" => trip::room(device, out, 1000, firmware),
        "trip-deep" => trip::deep(device, out, Kind::One, 10, 20000, 120),
        "trip-deep-half" => trip::deep(device, out, Kind::One, 10, 10000, 60),
        "trip-deep-short" => trip::deep(device, out, Kind::One, 2, 4000, 40),
        "trip-deep-two" => trip::deep(device, out, Kind::Two, 5, 20000, 60),
        "trip-deep-two-half" => trip::deep(device, out, Kind::Two, 5, 8000, 40),
        "trip-deep-two-short" => trip::deep(device, out, Kind::Two, 2, 4000, 40),
        "trip-deep-motor" => trip::deep(device, out, Kind::Motor, 5, 10000, 60),
        "trip-deep-motor-half" => trip::deep(device, out, Kind::Motor, 5, 4000, 20),
        "trip-deep-motor-short" => trip::deep(device, out, Kind::Motor, 2, 2000, 20),
        "trip-deep-heavy" => trip::deep(device, out, Kind::Heavy, 5, 10000, 60),
        "trip-deep-heavy-short" => trip::deep(device, out, Kind::Heavy, 2, 2000, 20),
        "trip-deep-fridge" => trip::deep(device, out, Kind::Fridge, 5, 10000, 60),
        "trip-deep-fridge-short" => trip::deep(device, out, Kind::Fridge, 2, 2000, 20),
        "trip-deep-drive" => trip::deep(device, out, Kind::Drive, 5, 10000, 60),
        "trip-deep-drive-short" => trip::deep(device, out, Kind::Drive, 2, 2000, 20),
        "trip-deep-ramp" => trip::deep(device, out, Kind::Rising, 5, 20000, 60),
        "trip-deep-ramp-half" => trip::deep(device, out, Kind::Rising, 5, 8000, 40),
        "trip-deep-ramp-short" => trip::deep(device, out, Kind::Rising, 2, 4000, 40),
        "jump" => asked(more::jump(device, out, 400, firmware), out, "jump"),
        "jump-quick" => asked(more::jump(device, out, 80, firmware), out, "jump"),
        "sun" => asked(more::sun(device, out, 20, true, firmware), out, "sun"),
        "sun-quick" => asked(more::sun(device, out, 8, false, firmware), out, "sun"),
        "house" => more::house(device, out, 2000, firmware),
        "house-quick" => more::house(device, out, 300, firmware),
        "wave" => asked(more::wave(device, out, 100, firmware), out, "wave"),
        "wave-quick" => asked(more::wave(device, out, 24, firmware), out, "wave"),
        "trip-planted" => trip::planted(device, out),
        "trip-healthy" => trip::healthy(device, out, 10000, firmware),
        "trip-healthy-quick" => trip::healthy(device, out, 1000, firmware),
        "trip-healthy-trace" => trip::healthy_traced(device, out, 10000, firmware),
        "trip-island-trace" => trip::island_traced(device, out, firmware),
        _ => Err(format!("there is no room {}", name)),
    }
}

/// A room whose limit the device file doesn't state has nothing to judge by, so it says that it did not run.
fn asked(found: Result<bool, String>, out: &str, room: &str) -> Result<bool, String> {
    match found {
        Err(why) if why.contains("has no rules.") => findings::not_run(out, room, &why),
        _ => found,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: twin DEVICE.json ROOM [OUT [FIRMWARE]]");
        std::process::exit(2);
    }
    let out = if args.len() > 3 { args[3].clone() } else { String::from("out") };
    let firmware = if args.len() > 4 { args[4].clone() } else { String::new() };
    let text = match std::fs::read_to_string(&args[1]) {
        Ok(text) => text,
        Err(_) => {
            eprintln!("twin: couldn't read {}", args[1]);
            std::process::exit(2);
        }
    };
    let result = match Device::parse(&text) {
        Ok(device) => match device.check() {
            Ok(_) => room(&device, &args[2], &out, &firmware),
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
