//! The spoil cases of tests/stations.py, the core: the edits of tests/spoiled.json on a device file, on the board's
//! edits and on the columns of an answer of ngspice, and the tally of a group. It is pure: it is given the texts and
//! the numbers and returns the spoiled ones and what to print. The binary //spoil:spoil reads and writes the files and
//! starts the twin. The tally's counts are proved (`tally.rt`).

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests;

pub mod board;
pub mod device;
pub mod raw;
pub mod report;
pub mod tally;
