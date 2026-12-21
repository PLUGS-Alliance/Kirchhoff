//! The class specification's scoring, the scorecard and the stations table of the Kirchhoff Bench, in Rattle: ports of
//! bench/classspec.py (`judge`, `best`, `builds`), bench/scorecard.py (`scorecard`) and bench/stations_table.py
//! (`stations`). The core is pure: it reads every file through the engine's Store port and takes its limits through
//! the Specification port, so the stamp names every input and a test can hand it files held in memory. The facts it
//! grades by are in bench/classspec.json and bench/scorecard.json (`facts`), which the Python reads too.
//!
//! What is proved: `hold` (src/hold.rt) gives a value between its bounds, and specs/Best.antt states both indexes over
//! the real numbers and proves what they promise. README.md says what is equal to the Python and how it was checked.

pub mod best;
pub mod builds;
pub mod facts;
pub mod hold;
pub mod judge;
pub mod scorecard;
pub mod stations;
pub mod value;

#[cfg(test)]
mod tests;
