//! The engine's adapters that reach the world: the disk (the Store port), programs (the process port, through //run,
//! which calls the C library's posix_spawnp), the clock, the log, and the pinned specification (through spec_pinned,
//! which starts git). The core (//engine:engine) holds none of this. No proof covers this crate: //run calls foreign
//! code, so the crate is built with proved = False, and so are the front doors that use it.

use engine::pinned::{same_limits, Pinned};
use engine::ports::{refused, Clock, Programs, Ran, Refused, Store, Tell};
use std::time::Instant;

/// Files under the repository's root, the programs it starts, the clock and the log: one adapter for each port.
pub struct Disk {
    /// The repository's folder.
    pub root: String,
    /// Each input read: its name (relative to the root where it is under it) and its sha256.
    ledger: Vec<(String, String)>,
    begun: Instant,
    /// Print each line that the engine tells, or keep them only.
    pub echo: bool,
    /// Every line that the engine told.
    pub said: String,
    /// Files that only the Specification port reads: the limits. Any later read of one is refused, so the core
    /// takes a limit only through the port.
    port_only: Vec<String>,
}

fn join(folder: &str, name: &str) -> String {
    if name.starts_with('/') {
        String::from(name)
    } else if folder.ends_with('/') {
        format!("{}{}", folder, name)
    } else {
        format!("{}/{}", folder, name)
    }
}

fn parent(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => String::from("/"),
        Some(at) => String::from(&trimmed[..at]),
        None => String::from("."),
    }
}

impl Disk {
    pub fn new(root: &str, echo: bool) -> Disk {
        Disk { root: String::from(root), ledger: Vec::new(), begun: Instant::now(), echo, said: String::new(), port_only: Vec::new() }
    }

    /// Where a path is: under the root unless it is absolute.
    pub fn place(&self, path: &str) -> String {
        join(&self.root, path)
    }

    /// How the stamp names a path: relative to the root where it is under it.
    fn name(&self, path: &str) -> String {
        let whole = self.place(path);
        let prefix = if self.root.ends_with('/') { self.root.clone() } else { format!("{}/", self.root) };
        match whole.strip_prefix(prefix.as_str()) {
            Some(rest) => String::from(rest),
            None => whole,
        }
    }

    fn files_in(&self, folder: &str) -> Vec<(String, bool)> {
        let mut out = Vec::new();
        if let Ok(entries) = std::fs::read_dir(self.place(folder).as_str()) {
            for entry in entries {
                let Ok(entry) = entry else {
                    continue;
                };
                let name = entry.file_name();
                let Some(name) = name.to_str() else {
                    continue;
                };
                let is_dir = match entry.file_type() {
                    Ok(kind) => kind.is_dir(),
                    Err(_) => false,
                };
                out.push((String::from(name), is_dir));
            }
        }
        out
    }

    /// Refuses a file that only the Specification port reads.
    fn not_the_ports(&self, path: &str) -> Result<(), Refused> {
        let asked = self.name(path);
        for kept in &self.port_only {
            if kept.as_str() == asked.as_str() {
                return refused(format!("{} is read only through the Specification port", asked));
            }
        }
        Ok(())
    }

    fn walk(&self, folder: &str, ending: &str, out: &mut Vec<String>) {
        for (name, is_dir) in self.files_in(folder) {
            let path = join(folder, &name);
            if is_dir {
                self.walk(&path, ending, out);
            } else if name.ends_with(ending) {
                out.push(path);
            }
        }
    }
}

impl Store for Disk {
    fn input(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        self.not_the_ports(path)?;
        let bytes = match std::fs::read(self.place(path).as_str()) {
            Ok(bytes) => bytes,
            Err(_) => return refused(format!("{} can't be read", path)),
        };
        let name = self.name(path);
        let hash = sha256::hex(&bytes);
        let mut seen = false;
        for (path, had) in &self.ledger {
            if path.as_str() == name.as_str() {
                seen = true;
                if had.as_str() != hash.as_str() {
                    return refused(format!("{} changed while the engine read it", name));
                }
            }
        }
        if !seen {
            self.ledger.push((name, hash));
        }
        Ok(bytes)
    }

    fn hashed(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        self.not_the_ports(path)?;
        match std::fs::read(self.place(path).as_str()) {
            Ok(bytes) => Ok(bytes),
            Err(_) => refused(format!("{} can't be read", path)),
        }
    }

    fn output(&mut self, path: &str) -> Option<Vec<u8>> {
        if self.not_the_ports(path).is_err() {
            return None;
        }
        std::fs::read(self.place(path).as_str()).ok()
    }

    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), Refused> {
        let whole = self.place(path);
        let folder = parent(&whole);
        if std::fs::create_dir_all(folder.as_str()).is_err() {
            return refused(format!("the folder {} can't be made", folder));
        }
        match std::fs::write(whole.as_str(), bytes) {
            Ok(()) => Ok(()),
            Err(_) => refused(format!("{} can't be written", path)),
        }
    }

    fn exists(&mut self, path: &str) -> bool {
        std::fs::metadata(self.place(path).as_str()).is_ok()
    }

    fn matching(&mut self, pattern: &str) -> Result<Vec<String>, Refused> {
        let folder = parent(pattern);
        let last = match pattern.rfind('/') {
            Some(at) => &pattern[at + 1..],
            None => pattern,
        };
        if folder.contains('*') {
            return refused(format!("{}: a pattern may hold a star in its last part only", pattern));
        }
        let mut out = Vec::new();
        match last.find('*') {
            None => {
                if std::fs::metadata(self.place(pattern).as_str()).is_ok() {
                    out.push(String::from(pattern));
                }
            }
            Some(at) => {
                let (before, after) = (&last[..at], &last[at + 1..]);
                if after.contains('*') {
                    return refused(format!("{}: a pattern may hold one star", pattern));
                }
                for (name, is_dir) in self.files_in(&folder) {
                    if !is_dir && name.len() >= before.len() + after.len() && name.starts_with(before) && name.ends_with(after) {
                        out.push(join(&folder, &name));
                    }
                }
            }
        }
        Ok(out)
    }

    fn under(&mut self, folder: &str, ending: &str) -> Result<Vec<String>, Refused> {
        let mut out = Vec::new();
        self.walk(folder, ending, &mut out);
        Ok(out)
    }

    fn ledger(&self) -> Vec<(String, String)> {
        self.ledger.clone()
    }
}

impl Programs for Disk {
    fn run(&mut self, program: &str, arguments: &[String], folder: Option<&str>) -> Result<Ran, Refused> {
        // A program named by a path under the root is found there; a bare name is found on PATH.
        let found = if program.contains('/') { self.place(program) } else { String::from(program) };
        let mut words: Vec<&str> = Vec::new();
        for word in arguments {
            words.push(word.as_str());
        }
        let at = match folder {
            Some(folder) => self.place(folder),
            None => self.root.clone(),
        };
        let done = match run::run(found.as_str(), &words, Some(at.as_str()), None) {
            Ok(done) => done,
            Err(why) => return refused(format!("{} could not be started: {}", found, why)),
        };
        let code = match done.status {
            run::Status::Exited(code) => code as i32,
            run::Status::Killed(signal) => -(signal as i32),
        };
        Ok(Ran {
            code,
            stdout: String::from_utf8_lossy(&done.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&done.stderr).into_owned(),
        })
    }
}

impl Clock for Disk {
    fn seconds(&mut self) -> f64 {
        self.begun.elapsed().as_secs_f64()
    }
}

impl Tell for Disk {
    fn tell(&mut self, line: &str) {
        if self.echo {
            println!("{}", line);
        }
        self.said.push_str(line);
        self.said.push('\n');
    }
}

/// The engine's facts, the class file and the specification of one class: the class that the design file at `design`
/// names, or the pinned one if it names none or there is no design.
pub fn opened(disk: &mut Disk, design: Option<&str>, strict: bool) -> Result<(engine::config::Config, Pinned), Refused> {
    let class = classes::name_for(&disk.root, design).map_err(Refused)?;
    opened_class(disk, &class, strict)
}

/// The same for a class by its name.
pub fn opened_class(disk: &mut Disk, class: &str, strict: bool) -> Result<(engine::config::Config, Pinned), Refused> {
    // The pin first: a class without one is refused as that, whether or not it has a class file.
    spec_pinned::pin_path(&disk.root, Some(class))?;
    let config = engine::grade::config(disk, class)?;
    let spec = specification_of(disk, Some(class), strict)?;
    Ok((config, spec))
}

/// The specification, from PLUGS's files at the pinned commit and the limits file, with the pin and the limits file
/// read through the Store as well, so the stamp names them by hash.
fn specification_of(disk: &mut Disk, class: Option<&str>, strict: bool) -> Result<Pinned, Refused> {
    let spec = spec_pinned::load(&disk.root, class, strict)?;
    let pin_name = spec_pinned::pin_path(&disk.root, class)?;
    let pin_bytes = disk.input(&pin_name)?;
    let pin = spec_core::read_json(&pin_bytes, &pin_name)?;
    let limits = spec_pinned::limits_path(&spec.class);
    let limits_bytes = disk.input(&limits)?;
    let pinned = Pinned { spec, pin };
    same_limits(&pinned, &sha256::hex(&limits_bytes))?;
    disk.port_only.push(limits);
    Ok(pinned)
}

/// The repository's root: `$KIRCHHOFF_ROOT`, the workspace under `bazel run`, or the nearest folder that holds the pin.
pub fn root() -> Result<String, Refused> {
    spec_pinned::root()
}

/// A path that the user gave, made whole: against the folder `bazel run` was called from, or the working folder.
pub fn whole_path(path: &str) -> String {
    if path.starts_with('/') {
        return String::from(path);
    }
    let base = match std::env::var("BUILD_WORKING_DIRECTORY") {
        Ok(folder) if !folder.is_empty() => folder,
        _ => match std::env::current_dir() {
            Ok(here) => match here.to_str() {
                Some(here) => String::from(here),
                None => String::from("."),
            },
            Err(_) => String::from("."),
        },
    };
    join(&base, path)
}

/// The Solver port's adapter that engine.json's `adapters.solver` names: ngspice in KiCad's image, started through
/// Docker as tests/spice.py starts it, each deck in OUT/decks, as bench/stations.py keeps them. Each answer, NAME.raw,
/// is removed from OUT/decks once it is read, as bench/score.py removed them: a hand-in's answers are some 35 files
/// of several MB each. With `$KIRCHHOFF_SPICE_CACHE` set to a folder, each answer is kept there by the sha256 of its
/// deck, and a deck seen before is not solved again.
pub enum Ngspice {
    Plain(docker::Docker),
    Kept(docker::Cached<docker::Docker>),
}

impl solver::Solver for Ngspice {
    fn solve(&mut self, decks: &[(String, String)], workers: usize) -> Vec<solver::Told> {
        match self {
            Ngspice::Plain(s) => {
                let told = s.solve(decks, workers);
                for (name, _) in decks {
                    let _ = std::fs::remove_file(format!("{}/{}.raw", s.folder, name).as_str());
                }
                told
            }
            Ngspice::Kept(s) => s.solve(decks, workers),
        }
    }
}

pub fn solver(disk: &Disk, config: &engine::config::Config, out: &str) -> Result<Ngspice, Refused> {
    let block = config.adapter("solver")?;
    let cache = match std::env::var("KIRCHHOFF_SPICE_CACHE") {
        Ok(folder) if !folder.is_empty() => Some(folder),
        _ => None,
    };
    let folder = match &cache {
        Some(folder) => folder.clone(),
        None => format!("{}/decks", out),
    };
    let docker = docker::Docker {
        image: engine::config::need_text(block, &["image"])?,
        code: disk.place(&engine::config::need_text(block, &["code"])?),
        inside: engine::config::need_text(block, &["inside"])?,
        folder: folder.clone(),
    };
    Ok(match cache {
        Some(_) => Ngspice::Kept(docker::Cached::new(docker, &folder, true)),
        None => Ngspice::Plain(docker),
    })
}
