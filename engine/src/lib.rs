//! The Kirchhoff Bench's grading engine: `grade(design, specification, profile) -> stamped result`.
//!
//! The core is pure: it reaches files, programs, the clock and the specification only through the ports
//! (`ports.rs`), so a new device, test, utility or simulator is a new file or a new adapter. engine/adapters holds the
//! adapters that read files and start programs; engine/grade and engine/mcp are the front doors. See README.md for
//! what is equal to the Python Bench, what is proved, and what is not done yet.

pub mod builder;
pub mod config;
pub mod grade;
pub mod pinned;
pub mod ports;
pub mod pyjson;
pub mod score;
pub mod seal;
pub mod stamp;
pub mod stations;

pub use grade::{grade, Ask};

#[cfg(test)]
mod tests;
