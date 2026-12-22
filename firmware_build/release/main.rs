//! firmware/release.py in Rattle: builds the firmware anew, twice, and compares it with a record that was kept. Anyone
//! can run this.
//!
//!     release TWIN [--record results/micro-inverter/release.json]
//!
//! It says whether the image has the SHA-256 that the record names. Another version of the compiler gives another
//! image, and then it says which version the record needs. A match shows that the record is of these sources. It can't
//! show what a chip in somebody's house holds: nothing on the device tells that yet.
//!
//! Each build is //firmware_build's, in this program, into its own temporary folder and with its own Rust library, so
//! the library is built anew each time. The record's default is firmware/build.json's `release.record`; the verdict is
//! //firmware_build/core's `release::verdict`.

use firmware_build::{build, facts, Asked};
use firmware_build_core::release::verdict;
use pyjson::args::{prog, read, usage, Count, Kind, Optional, Positional, Read};
use pypath::join;

const POSITIONALS: [Positional; 1] = [Positional { name: "twin", count: Count::One, choices: &[], kind: Kind::Text }];

const OPTIONS: [Optional; 1] = [Optional { name: "--record", count: Count::One, required: false, kind: Kind::Text }];

const HELP: &str = "positional arguments:
  twin

options:
  -h, --help       show this help message and exit
  --record RECORD";

/// The two builds, each in a folder of its own under the temporary folder.
const TURNS: [&str; 2] = ["one", "two"];

fn stop(why: &str) -> ! {
    eprintln!("{}", why);
    std::process::exit(1)
}

fn json_file(path: &str) -> Result<pyjson::Value, String> {
    if !pypath::exists(path) {
        return Err(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}'", path));
    }
    match pyjson::loads(&pypath::read_text(path)?) {
        Ok(value) => Ok(value),
        Err(why) => Err(format!("json.decoder.JSONDecodeError: {}", why.text())),
    }
}

/// Both builds' release.json, in order, or the message of the build that stopped.
fn both(facts: &firmware_build::Facts, spec: &spec_core::Spec, twin: &str, folder: &str) -> Result<Vec<pyjson::Value>, String> {
    let mut made = Vec::new();
    for turn in TURNS {
        let place = join(folder, turn);
        let mut asked = Asked::new(facts, twin, &join(&place, "made"));
        asked.cache = join(&place, "cache");
        build(facts, spec, &asked)?;
        made.push(json_file(&join(&join(&place, "made"), "release.json"))?);
    }
    Ok(made)
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let name = match arguments.first() {
        Some(first) => prog(first),
        None => String::from("release.py"),
    };
    let given = match read(&POSITIONALS, &OPTIONS, &arguments[1..]) {
        Read::Given(given) => given,
        Read::Help => {
            println!("{}", usage(&name, &["[-h]", "[--record RECORD]"], &["twin"]));
            println!();
            println!("{}", HELP);
            std::process::exit(0);
        }
        Read::Wrong(why) => {
            eprintln!("{}", usage(&name, &["[-h]", "[--record RECORD]"], &["twin"]));
            eprintln!("{}: error: {}", name, why);
            std::process::exit(2);
        }
    };
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => stop(&why.0),
    };
    let facts = match facts(&root, None) {
        Ok(facts) => facts,
        Err(why) => stop(&why),
    };
    let record = match given.word(0) {
        Some(word) => String::from(word),
        None => facts.record.clone(),
    };
    let kept = match json_file(&record) {
        Ok(kept) => kept,
        Err(why) => stop(&why),
    };
    let spec = match spec_pinned::load_for(&root, &facts.device, false) {
        Ok(spec) => spec,
        Err(why) => stop(&why.0),
    };
    let folder = match planted::temporary_folder() {
        Ok(folder) => folder,
        Err(why) => stop(&why),
    };
    let made = both(&facts, &spec, given.positional(0).unwrap_or(""), &folder);
    planted::remove_temporary(&folder);
    let made = match made {
        Ok(made) => made,
        Err(why) => stop(&why),
    };
    match verdict(&kept, &made[0], &made[1]) {
        Ok(line) => println!("{}", line),
        Err(why) => stop(&why),
    }
}
