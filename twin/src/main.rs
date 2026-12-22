//! The twin: carries one device through every station, from one device file.
//!
//! `twin DEVICE.json STATION [OUT [FIRMWARE]]` runs one station, writes what it found to the folder `OUT`, and prints it in
//! short. The answer is in the exit code: 0 for a pass, 1 for a fail, 2 if the station couldn't work. `FIRMWARE` is a folder
//! that `//firmware_build:build` made. With it, the chip with that program gives the orders in the rig. Without it, the control
//! code does, as Rattle compiles it for this computer.
//!
//! `DEVICE.json:PROFILE` reads the file under one of its settings profiles, such as `devices/micro-inverter.json:hydro-quebec`.
//! The station's findings then carry the profile's name, as `trip-hydro-quebec`, the first profile's too if it is named. See `profile.rs`.

#[macro_use]
mod kept;

mod answer;
mod build;
mod circuit;
mod draw;
mod factory;
mod findings;
mod firmware;
mod coarse;
mod heat;
mod load;
mod more;
mod plan;
mod profile;
mod program;
mod progress;
mod relay;
mod rig;
mod rigs;
mod soc;
mod trip;
mod verdict;

use device::Device;
use crate::rigs::Rig;
use crate::verdict::Kind;

fn station(device: &Device, name: &str, out: &str, firmware: &str) -> Result<bool, String> {
    match name {
        "schematic" => draw::station(device, out),
        "board" => build::station(device, out, &vec![build::seed(device)?], 4000, 24, 1),
        "board-search" => build::station(device, out, &build::span(1, 200), 900, 3, 2),
        "board-cool" => build::cooled(device, out),
        "board-judge" => build::judged(out),
        "kicad" => build::kicad(out),
        "factory" => factory::station(device, out),
        "factory-planted" => factory::planted(device, out),
        "circuit" => answer::station(device, out, false, firmware),
        "circuit-short" => answer::station(device, out, true, firmware),
        "circuit-decks" => circuit::write(device, out, false, firmware),
        "circuit-decks-short" => circuit::write(device, out, true, firmware),
        "heat" => heat::station(device, out),
        "heat-planted" => heat::planted(device, out),
        "heat-deck" => heat::deck(device, out),
        "heat-answer" => heat::answer(device, out),
        "firmware-settings" => firmware::settings(device, out),
        "firmware-boot" => firmware::boot(device, firmware),
        "firmware" => firmware::station(device, out, firmware),
        "film-wait" => firmware::film_wait(device, out, firmware),
        "film-start" => firmware::film_start(device, out, firmware),
        "film-wave" => firmware::film_wave(device, out, firmware),
        "load" => load::load(device, out),
        "relay" | "relay-quick" if rigs::of(device)? == Rig::SwitchedLoad => load::relay(device, out),
        "relay" => asked(relay::station(device, out, 400, firmware), out, "relay"),
        "relay-quick" => asked(relay::station(device, out, 80, firmware), out, "relay"),
        "trip" => trip::station(device, out, 10000, firmware),
        "trip-quick" => trip::station(device, out, 1000, firmware),
        "trip-deep" => trip::deep(device, out, "trip-deep", Kind::One, 10, 20000, 120),
        "trip-deep-half" => trip::deep(device, out, "trip-deep-half", Kind::One, 10, 10000, 60),
        "trip-deep-short" => trip::deep(device, out, "trip-deep-short", Kind::One, 2, 4000, 40),
        "trip-deep-two" => trip::deep(device, out, "trip-deep-two", Kind::Two, 5, 20000, 60),
        "trip-deep-two-half" => trip::deep(device, out, "trip-deep-two-half", Kind::Two, 5, 8000, 40),
        "trip-deep-two-short" => trip::deep(device, out, "trip-deep-two-short", Kind::Two, 2, 4000, 40),
        "trip-deep-motor" => trip::deep(device, out, "trip-deep-motor", Kind::Motor, 5, 10000, 60),
        "trip-deep-motor-half" => trip::deep(device, out, "trip-deep-motor-half", Kind::Motor, 5, 4000, 20),
        "trip-deep-motor-short" => trip::deep(device, out, "trip-deep-motor-short", Kind::Motor, 2, 2000, 20),
        "trip-deep-heavy" => trip::deep(device, out, "trip-deep-heavy", Kind::Heavy, 5, 10000, 60),
        "trip-deep-heavy-short" => trip::deep(device, out, "trip-deep-heavy-short", Kind::Heavy, 2, 2000, 20),
        "trip-deep-fridge" => trip::deep(device, out, "trip-deep-fridge", Kind::Fridge, 5, 10000, 60),
        "trip-deep-fridge-short" => trip::deep(device, out, "trip-deep-fridge-short", Kind::Fridge, 2, 2000, 20),
        "trip-deep-drive" => trip::deep(device, out, "trip-deep-drive", Kind::Drive, 5, 10000, 60),
        "trip-deep-drive-short" => trip::deep(device, out, "trip-deep-drive-short", Kind::Drive, 2, 2000, 20),
        "trip-deep-ramp" => trip::deep(device, out, "trip-deep-ramp", Kind::Rising, 5, 20000, 60),
        "trip-deep-ramp-half" => trip::deep(device, out, "trip-deep-ramp-half", Kind::Rising, 5, 8000, 40),
        "trip-deep-ramp-short" => trip::deep(device, out, "trip-deep-ramp-short", Kind::Rising, 2, 4000, 40),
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
        "trip-healthy-trace-quick" => trip::healthy_traced(device, out, 1000, firmware),
        "trip-island-trace" => trip::island_traced(device, out, firmware),
        "trip-bits" => trip::bits(device, out, 1000, 192, true, firmware),
        "trip-bits-few" => trip::bits(device, out, 1000, 16, true, firmware),
        "spell" => trip::spell(device, out, firmware),
        "trip-pace" => trip::bits(device, out, 1000, 192, false, firmware),
        _ => Err(format!("there is no station {}", name)),
    }
}

/// A station whose limit the device file doesn't state has nothing to judge by, so it says that it did not run.
fn asked(found: Result<bool, String>, out: &str, station: &str) -> Result<bool, String> {
    match found {
        Err(why) if why.contains("has no rules.") => findings::not_run(out, station, &why),
        _ => found,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: twin DEVICE.json STATION [OUT [FIRMWARE]]");
        std::process::exit(2);
    }
    let out = if args.len() > 3 { args[3].clone() } else { String::from("out") };
    let firmware = if args.len() > 4 { args[4].clone() } else { String::new() };
    // A profile's name stands after the last colon, if no folder does.
    let (path, profile) = match args[1].rsplit_once(':') {
        Some((path, name)) if !name.contains('/') => (String::from(path), String::from(name)),
        _ => (args[1].clone(), String::new()),
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => {
            eprintln!("twin: couldn't read {}", path);
            std::process::exit(2);
        }
    };
    progress::begin(&args[2]);
    let result = match Device::parse(&text) {
        Ok(device) => match device.check() {
            Ok(_) => match profile::named(&device, &profile) {
                Ok(device) => kept::through(&device, &args[2], &out, &firmware, station),
                Err(fault) => Err(fault),
            },
            Err(faults) => Err(faults.join("\n")),
        },
        Err(fault) => Err(fault),
    };
    progress::end();
    match result {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(fault) => {
            eprintln!("twin: {}", fault);
            std::process::exit(2);
        }
    }
}
