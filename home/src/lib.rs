//! The home: a house's air and its contents as two stores of heat, the devices in it, and the furnace and thermostat
//! that keep it warm.
//!
//! This is a port of the house in GridLAB-D's residential module (`house_e`, PNNL, version 5.3.0), by its method of
//! equivalent thermal parameters (ETP): one node for the air, one for the mass of the walls and contents, joined to each
//! other and to the outdoors by conductances that come from the house's R-values, areas and air changes. Between two
//! moments when nothing but the temperatures changes, the two temperatures have an exact solution, a sum of two
//! decaying exponentials. GridLAB-D is under Battelle's licence (see `NOTICE`), which allows a port that keeps its
//! notice. Nothing here was copied as code: the equations were read from `residential/house_e.cpp` and written again.
//!
//! Units are SI inside: metres, watts, joules, kelvins, seconds, and temperatures in degrees Celsius. GridLAB-D counts
//! in feet, Btu, degrees Fahrenheit and hours. [`gld`] holds its constants as it counts them, so that a house given in
//! either set of units comes out the same.
//!
//! None of this is proved. It is Rattle's Rust dialect, safe but unproved, as the twin is. `homecheck` runs it beside
//! GridLAB-D and judges the difference.

pub mod etp;
pub mod gld;
pub mod house;
pub mod hvac;
pub mod run;
pub mod sun;
