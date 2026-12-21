//! The drawing server's tests, in process: tests/refusals.py's tries and tests/score.py's four sets, made against the
//! server's own session (the `drawing_server` crate, `server/session/`), from the data files in tries/ and given/.
//!
//! - `formula` (proved): score.py's score, and that a checker that gives every board one answer scores 0.
//! - `tries`: refusals.py's steps, against any `Server`: the server's session in process, or the built server over its
//!   pipe.
//! - `score`: score.py's sets, made again, held to Python's sha256, judged and scored.
//! - `label`: score.py's labelling geometry, `square` and `keeps`, in whole nanometres: each recorded label worked out
//!   again.

pub mod formula;
pub mod label;
pub mod number;
pub mod score;
pub mod tries;
