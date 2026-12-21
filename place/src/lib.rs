//! The Bench's stages 6 to 10, the device in place, in Rattle: the house, the neighbourhood, the city, the province and
//! the country, and what every stage shares (`common`, `value`, `sha`, `arr`, `csv`, `place`).
//!
//! This library reads files and decides; it starts no program. The command line in `main/` is the adapter that starts
//! `git` (through `//run`) for a file pinned in another of PLUGS's repositories, and hands its bytes in.

#![targets("x86_64-linux")]

pub mod arr;
pub mod common;
pub mod csv;
pub mod place;
pub mod s06;
pub mod s07;
pub mod s08;
pub mod s09;
pub mod s10;
pub mod sha;
pub mod value;

#[cfg(test)]
mod tests;
