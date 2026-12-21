//! The family's builder: a hand-in, a list of catalogue parts and the nets that they join, becomes a device file that
//! the twin's stations and the Bench's stations can read, or a list of refusals that each name a rule of the family.
//!
//! The core is a pure function from data to a device or refusals: `build(&given.read()?, &hand_in)`. It reads nothing
//! from disk. The files come in through `Given`, which the command line (`main/main.rs`) fills from
//! `bench/family.json`, `bench/kinds.json`, `family/pins.json`, the catalogue and the family's reference device.
//! Code holds methods, and files hold facts: no designator, net, pin, limit or figure is written here.
//!
//! This is a port of `bench/family.py`'s `build`, and gives the same device files and the same refusals, in the same
//! order. See README.md for how that was checked and what isn't done yet.

pub mod apart;
pub mod build;
pub mod circuit;
pub mod data;
pub mod derive;
pub mod holds;
pub mod obj;
pub mod py;
pub mod wires;

pub use build::{build, Refused};
pub use data::Given;
pub use derive::derive;

