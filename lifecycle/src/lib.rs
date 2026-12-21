//! The Bench's stages 1 to 5 in Rattle, the device's life from its design to its teardown: design, supply, assembly,
//! test and teardown. Each reads its facts from `worlds/<id>.json` and writes what `stages/sNN_*.py` writes.
#![targets("x86_64-linux")]

pub mod chance;
pub mod device;
pub mod s01;
pub mod s02;
pub mod s03;
pub mod s04;
pub mod s05;

#[cfg(test)]
mod tests;
