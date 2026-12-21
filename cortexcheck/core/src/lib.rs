//! The part of the check against Renode that starts no program: it draws tests, builds programs, writes Renode's
//! platform and script from the chip's file, and compares the two answers.

pub mod elf;
pub mod guards;
pub mod judge;
pub mod one;
pub mod pairs;
pub mod parts;
pub mod places;
pub mod random;
pub mod renode;
pub mod scenes;
pub mod station;
