//! `stations_table [--check]`: bench/stations_table.py's command line, in Rattle. It writes STATIONS.md from
//! bench/stations.json and stage 4's facility in worlds/test.json, with each limit from the pinned specification
//! under the default profile; `--check` says whether STATIONS.md is that already, and fails if it is not.

use adapters::{root, specification, Disk};
use classspec::value::read;
use engine::ports::{Refused, Specification, Store};
use engine::stations::AtProfile;

fn run(check: bool) -> Result<bool, Refused> {
    let root = root()?;
    let mut disk = Disk::new(&root, false);
    let spec = specification(&mut disk, false)?;
    let stations = read(&mut disk, "bench/stations.json")?;
    let world = read(&mut disk, "worlds/test.json")?;
    // The device of the specification's class, as stages/bench_device.py reads it.
    let device = read(&mut disk, &format!("devices/{}.json", spec.class()))?;
    let limits = AtProfile { spec: &spec, profile: spec.default_profile() };
    let text = classspec::stations::table(&stations, &world, &device, &limits)?;
    if check {
        let same = match disk.output("STATIONS.md") {
            Some(bytes) => bytes == text.as_bytes(),
            None => false,
        };
        if same {
            println!("STATIONS.md is what stations.json says");
        } else {
            println!("STATIONS.md is not what stations.json says: run bazel run //classspec:stations_table");
        }
        return Ok(same);
    }
    disk.write("STATIONS.md", text.as_bytes())?;
    println!("wrote STATIONS.md");
    Ok(true)
}

fn main() {
    let mut check = false;
    for word in std::env::args() {
        if word.as_str() == "--check" {
            check = true;
        }
    }
    match run(check) {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(Refused(why)) => {
            eprintln!("refused: {}", why);
            std::process::exit(1);
        }
    }
}
