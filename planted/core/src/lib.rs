//! The planted changes' core: what tests/control.py and tests/planted.py decide, without a file or a program.
//!
//! - `plan`: the two plans, from tests/control-faults.json and tests/proof-faults.json.
//! - `judge`: tests/planted.py's verdict on one proof trial.
//! - `finding`: tests/control.py's reading of a proof's words and of a station's findings.
//! - `report`: the printed lines and control-planted.json.
//! - `ask` (proved): a faulty change that a station has refused asks no later station.
//! - `tally` (proved): the faulty, sound, missed and false-alarm cases are exactly their rules' picks, no more missed
//!   than faulty and no more false alarms than sound.

#[cfg(test)]
mod tests;

pub mod ask;
pub mod finding;
pub mod judge;
pub mod plan;
pub mod report;
pub mod tally;
