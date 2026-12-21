//! The full run of the twin, as tests/carry.py runs it and tests/keep.py keeps it: the core.
//!
//! It is pure: it is given tests/run.json, bench/stations.json, the profiles and the texts the run left, and returns the
//! plan, the texts to write and what to print. The binaries in //fullrun read and write the files and start the
//! programs. Three promises are proved (the `.rt` modules): `pairs`, `verdict` and `kept`.

#[cfg(test)]
mod tests;

pub mod keep;
pub mod kept;
pub mod pairs;
pub mod plan;
pub mod verdict;
