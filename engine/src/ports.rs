//! The ports: what the engine's core asks of the world. The core reaches nothing else; adapters plug in here.
//!
//! This is A. Cockburn's ports and adapters ("hexagonal architecture", 2005), as DATA-MODEL.md lays it out for the
//! Bench. The core composes a design with a profile, runs the stations a run names, collects their findings, scores
//! and stamps. Files, processes, the clock and the specification all come in through the traits below, so a new
//! device, test, utility or simulator is a new file or a new adapter, never a change to the core.

use json::Json;
pub use spec_core::Refused;

/// A refusal, as a value.
pub fn refused<T>(why: String) -> Result<T, Refused> {
    Err(Refused(why))
}

/// The Store port: the files the engine reads and writes.
///
/// Every input read through `input` is kept, by its path and sha256, and the stamp names them all. Outputs of
/// stations, which the engine collects, are read through `output` and are not inputs.
pub trait Store {
    /// An input file's bytes. Its path and sha256 are kept for the stamp.
    fn input(&mut self, path: &str) -> Result<Vec<u8>, Refused>;
    /// The bytes of a file that the stamp hashes as part of a set (the graders, the pool), not kept one by one.
    fn hashed(&mut self, path: &str) -> Result<Vec<u8>, Refused>;
    /// What a station wrote, if it is there.
    fn output(&mut self, path: &str) -> Option<Vec<u8>>;
    /// Writes a file, making its folder.
    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), Refused>;
    /// Whether a file or folder is there.
    fn exists(&mut self, path: &str) -> bool;
    /// The files that match one pattern of the stamp's grader list (`folder/*.py`, `folder/*`, `folder/name.json`),
    /// relative to the root.
    fn matching(&mut self, pattern: &str) -> Result<Vec<String>, Refused>;
    /// Every file under a folder, at any depth, whose name ends with `ending`, relative to the root.
    fn under(&mut self, folder: &str, ending: &str) -> Result<Vec<String>, Refused>;
    /// The inputs read so far, each with its sha256 in hexadecimal, in the order first read.
    fn ledger(&self) -> Vec<(String, String)>;
}

/// The process port: starts a program and waits for it.
pub trait Programs {
    fn run(&mut self, program: &str, arguments: &[String], folder: Option<&str>) -> Result<Ran, Refused>;
}

/// How a program ended, and what it said.
pub struct Ran {
    /// As Python's `returncode`: the exit status, or minus the signal that ended it.
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// The clock port: seconds since some fixed time.
pub trait Clock {
    fn seconds(&mut self) -> f64;
}

/// Where the engine says what it is doing, one line at a time.
pub trait Tell {
    fn tell(&mut self, line: &str);
}

/// The Specification port. spec_core's trait asks a limit by key under a profile, the rules of a profile, the row of
/// a limit and the profiles; grading also needs the revision's name and how it was checked, the profile's name,
/// the design composed with a profile, and the pinned files for the stamp.
pub trait Specification: spec_core::Specification {
    /// The specification's name, class, revision and pin, on one line.
    fn line(&self) -> String;
    /// How the pinned files were checked, or that they were not.
    fn checked(&self) -> String;
    /// The limits file by path and the first digits of its sha256.
    fn limits_name(&self) -> String;
    /// The class, such as `micro-inverter`.
    fn class(&self) -> String;
    /// The default profile.
    fn default_profile(&self) -> String;
    /// A profile's name: the default for `None` or "", refused if there is no such profile.
    fn profile_name(&self, name: Option<&str>) -> Result<String, Refused>;
    /// What the limits file says of a profile, such as its title.
    fn profile_said(&self, name: &str) -> Result<Json, Refused>;
    /// The figures of the Bench's own, as written.
    fn bench_figures(&self) -> Vec<(String, Json)>;
    /// One of the Bench's own tables, such as a limit line over frequency: its values as written, as bench/spec.py's
    /// `T` gives them. A missing one is refused.
    fn table(&self, key: &str) -> Result<Json, Refused>;
    /// A copy of the design with the profile's rules in it, as the twin reads it. A design with its own rules is refused.
    fn compose(&self, design: &Json, profile: Option<&str>) -> Result<Json, Refused>;
    /// The pinned files of PLUGS's repository, each with the sha256 the pin names.
    fn pinned_files(&self) -> Vec<(String, String)>;
}

/// The Design port for a hand-in: the family's builder turns it into a whole device file, or refuses it.
pub trait Builder {
    /// `Ok(Ok(device))`, or `Ok(Err(refusals))` for a hand-in that breaks a rule of the family; `Err` if the builder
    /// can't read its own data.
    fn build(&mut self, hand_in: &Json) -> Result<Result<Json, Vec<String>>, Refused>;
}

/// The Solver port is `solver::Solver` (solver/): named SPICE decks in, each one's answer (its columns, or why there
/// is none) out. The circuit stations (circuit_stations/) solve every deck through it. Its first adapter starts
/// ngspice in KiCad's image as tests/spice.py does (`solver:docker`, with a cache by the deck's sha256); the Rattle
/// port of ngspice on `whole-stack` plugs in as a second adapter, with no change to the stations.
pub use solver::Solver;

/// The Draw port is `draw::Draw` (draw/): one generator for every stage. Grading one design draws nothing.
pub use draw::Draw;
