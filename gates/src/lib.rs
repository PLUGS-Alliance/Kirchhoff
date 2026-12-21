//! The Bench's gates and score, in Rattle: the questions that a device file is asked (`circuit`), what a working device must
//! have (`complete`), the control board's rules (`small` and `trace`), and the score (`score`, `gate`).
//!
//! The core is pure: each function takes the data it judges (a device file, the kinds of part, the limits, the weights) as
//! values, and returns findings. Reading files is the caller's work, behind the ports in `data`: `Limits` for the
//! specification. `README.md` gives the mathematics and sources of each piece, and what is not done yet.

pub mod amount;
pub mod circuit;
pub mod complete;
pub mod data;
pub mod gate;
pub mod output;
pub mod roles;
pub mod stations;
pub mod score;
pub mod small;
pub mod trace;
