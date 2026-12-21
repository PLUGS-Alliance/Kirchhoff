//! The design checks in Rattle. So far the materials check, `materials/check.py`, and the sum of many devices,
//! `materials/add.py`: what a device is made of, in grams, from its device file and its routed board.
//!
//! The facts come from `materials/check.json`, which check.py reads too. The claims the check makes (which list names
//! a metal, which mass has somewhere to go, whether the board is the device file's) are made by checks proved to
//! mean them, in `listed.rt`. README.md says how the rest was shown equal to the Python.

pub mod add;
pub mod board;
pub mod facts;
pub mod grid;
pub mod listed;
pub mod num;
pub mod report;
pub mod weigh;

pub use facts::Facts;
