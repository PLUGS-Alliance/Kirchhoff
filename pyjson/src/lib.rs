//! JSON, numbers and texts as Python 3.11 reads and writes them.
//!
//! The Bench's tools were written in Python, and their ports to Rattle must print what they printed, byte for byte,
//! while the two are compared. This crate holds what that takes and nothing else: `json.loads` with its messages,
//! `json.dumps` with and without `indent`, the formats `.2f`, `,.0f`, `.0%` and `g`, `repr` and `round` of a
//! float, Python's arithmetic of `int` and `float`, and `splitlines`, `strip` and `repr` of a text.
//!
//! It is pure: it reads no file and starts no program. See README.md.

pub mod args;
pub mod format;
pub mod text;
pub mod value;

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests;

pub use format::{fixed, fixed_grouped, float_repr, general, percent, round_float, round_whole, Num};
pub use text::{number, repr, repr_text, splitlines, str_of, strip, value_of};
pub use value::{dumps, dumps_indent, int, loads, object, put, text, Fault, Value};
