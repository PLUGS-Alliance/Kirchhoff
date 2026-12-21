//! The planted faults: `bench/faults/faults.py` in Rattle. A model that hasn't seen the stations plants faults and
//! sound changes in the design; another model judges each one blind; the stations judge each one; and the tally counts
//! misses and false alarms where the planter and the reviewer agree.
//!
//! The core is pure: it takes the files' contents as values and returns what the Python writes and prints. The facts
//! come from `bench/faults/faults.json` (`facts`). Each edit of a planted change is checked by a proved check
//! (`changed.rt`) to change exactly what its row says. README.md says how this was shown equal to the Python, what is
//! proved, and what is not done yet.

pub mod apply;
pub mod changed;
pub mod facts;
pub mod flat;
pub mod plant;
pub mod py;
pub mod review;
pub mod tell;
pub mod texts;

#[cfg(test)]
mod tests;

pub use apply::apply;
pub use facts::{Edits, Facts};
pub use py::Refused;
