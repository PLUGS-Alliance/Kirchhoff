//! The specification side of the Bench, on the command line. It takes what `python3 bench/spec.py` takes and prints
//! what that prints:
//!
//!     spec check                                 # the pin, PLUGS's files and the limits file agree
//!     spec limits [--profile NAME]               # every limit of one profile, in SI units
//!     spec compose DESIGN OUT [--profile NAME]   # the design with the limits that the twin reads
//!     spec profiles                              # the profiles there are
//!
//! Each takes `--class CLASS` as well, for a class other than the one that requirements/specification.json names: its
//! pin is requirements/specifications/CLASS.json. `compose` takes the class that the design names, if it names one.
//!
//! A refusal is written to standard error as `refused: ...`, with exit status 1. A command line that can't be read
//! exits with 2.
//!
//! This is a front door. It reads the command line, hands the work to the adapter (`spec_pinned`) and the core
//! (`spec_core`), and prints. Run it in Kirchhoff's repository, under `bazel run`, or with `KIRCHHOFF_ROOT` set.

use spec_core::Refused;

const USAGE: &str = "usage: spec [-h] [--profile PROFILE] [--class CLASS] {check,limits,compose,profiles} [paths ...]";

const HELP: &str = "The specification side of the Bench, kept apart from the design and from the grader.

positional arguments:
  {check,limits,compose,profiles}
  paths

options:
  -h, --help         show this help message and exit
  --profile PROFILE
  --class CLASS";

struct Asked {
    what: String,
    paths: Vec<String>,
    profile: Option<String>,
    class: Option<String>,
}

fn wrong(why: &str) -> ! {
    eprintln!("{}", USAGE);
    eprintln!("spec: error: {}", why);
    std::process::exit(2)
}

/// The command line, read as Python's `argparse` reads `bench/spec.py`'s: `--profile` anywhere, in full or shortened,
/// with its value after it or after `=`.
fn ask(arguments: &[String]) -> Asked {
    let mut positional = Vec::new();
    let mut profile = None;
    let mut class = None;
    let mut i = 1;
    let mut options_end = false;
    while i < arguments.len() {
        let word = arguments[i].as_str();
        if !options_end && word == "--" {
            options_end = true;
        } else if !options_end && (word == "-h" || word == "--help") {
            println!("{}", USAGE);
            println!();
            println!("{}", HELP);
            std::process::exit(0);
        } else if !options_end && word.starts_with("--") && word.len() > 2 {
            let (name, value) = match word.find('=') {
                Some(at) => (&word[..at], Some(String::from(&word[at + 1..]))),
                None => (word, None),
            };
            let of_class = "--class".starts_with(name);
            if !of_class && !"--profile".starts_with(name) {
                wrong(&format!("unrecognized arguments: {}", word));
            }
            let value = match value {
                Some(value) => value,
                None => {
                    if i + 1 >= arguments.len() {
                        wrong(&format!("argument {}: expected one argument", if of_class { "--class" } else { "--profile" }));
                    }
                    i += 1;
                    arguments[i].clone()
                }
            };
            if of_class {
                class = Some(value);
            } else {
                profile = Some(value);
            }
        } else {
            positional.push(arguments[i].clone());
        }
        i += 1;
    }
    if positional.is_empty() {
        wrong("the following arguments are required: what");
    }
    let what = positional.remove(0);
    if what != "check" && what != "limits" && what != "compose" && what != "profiles" {
        wrong(&format!(
            "argument what: invalid choice: '{}' (choose from 'check', 'limits', 'compose', 'profiles')",
            what
        ));
    }
    Asked { what, paths: positional, profile, class }
}

/// A path from the command line, read against the folder that `bazel run` was called from, if it was.
fn from_caller(path: &str) -> String {
    if path.starts_with('/') {
        return String::from(path);
    }
    match std::env::var("BUILD_WORKING_DIRECTORY") {
        Ok(folder) if !folder.is_empty() => format!("{}/{}", folder, path),
        _ => String::from(path),
    }
}

/// Does what was asked, and returns the exit status.
fn answer(asked: &Asked) -> Result<i32, Refused> {
    let root = spec_pinned::root()?;
    let profile = match &asked.profile {
        Some(name) => Some(name.as_str()),
        None => None,
    };
    let class = match &asked.class {
        Some(class) => Some(class.clone()),
        // The class of the design, so that a design is never composed with another class's limits.
        None if asked.what == "compose" && asked.paths.len() == 2 => spec_pinned::class_of_design(&from_caller(&asked.paths[0])),
        None => None,
    };
    let class = match &class {
        Some(class) => Some(class.as_str()),
        None => None,
    };
    if asked.what == "check" {
        let spec = spec_pinned::load(&root, class, true)?;
        let problems = spec.problems()?;
        for line in spec.check_lines(&problems) {
            println!("{}", line);
        }
        return Ok(if problems.is_empty() { 0 } else { 1 });
    }
    let spec = spec_pinned::load(&root, class, false)?;
    if asked.what == "profiles" {
        for line in spec.profiles_lines() {
            println!("{}", line);
        }
    } else if asked.what == "limits" {
        let (lines, stopped) = spec.limits_lines(profile)?;
        for line in lines {
            println!("{}", line);
        }
        if let Some(why) = stopped {
            return Err(why);
        }
    } else {
        if asked.paths.len() != 2 {
            eprintln!("compose DESIGN OUT");
            return Ok(1);
        }
        // Under `bazel run`, both files are where the caller meant them. The path is printed as it was given.
        spec_pinned::compose_file(&spec, &from_caller(&asked.paths[0]), &from_caller(&asked.paths[1]), profile)?;
        println!("{}", spec_pinned::python_path(&asked.paths[1]));
    }
    Ok(0)
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let asked = ask(&arguments);
    match answer(&asked) {
        Ok(status) => std::process::exit(status),
        Err(Refused(why)) => {
            eprintln!("refused: {}", why);
            std::process::exit(1);
        }
    }
}
