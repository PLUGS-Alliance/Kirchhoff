//! One feeder of homes, written so that any cut of it gives the same bits.
//!
//! Each home is a small set of whole numbers: two temperatures, a tank, two batteries, and the timers of its heat pump,
//! water heater and inverter. A home reads its transformer's voltage and gives back the watts and vars that it draws.
//! The feeder adds those up and works out the next second's voltages. Everything that crosses between a home and the
//! feeder is a whole number, so a sum comes out the same in any order, on any number of machines, and on a GPU.
//!
//! This crate is in Rattle's Rust dialect and uses nothing but `Vec`, so that `rustc` can compile the same files to
//! WebAssembly, which Rattle can't. It holds methods only. Every figure comes in through [`case::Case`].
//!
//! Units: temperatures in 2^-24 degC, voltages in 2^-20 of nominal, power in watts, energy in joules, steps of 1 s.

pub mod case;
pub mod cut;
pub mod float;
pub mod grid;
pub mod home;
pub mod run;
