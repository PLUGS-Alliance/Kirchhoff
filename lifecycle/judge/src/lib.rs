//! The judgement of stages 3 and 4 of the Bench, with contracts (README.md, "The judge"). `specs/Judge.antt` says what
//! each function means; `proofs/Lib.antt` answers the goals.

pub mod judge;
pub use judge::{at_least_zero, share, verdict};

#[cfg(test)]
mod tests;
