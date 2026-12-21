//! The drawing server's tests, in process: tests/refusals.py's tries and tests/score.py's four sets, made against the
//! server's own dispatch to `drawing::api` (`session`, `looks`), from the data files in tries/ and given/.
//!
//! - `session` (proved): a refused call leaves the session as it was, and a taken one adds at most one log line.
//! - `formula` (proved): score.py's score, and that a checker that gives every board one answer scores 0.
//! - `looks`: the server's tools, as server/src/main.rs calls them.
//! - `tries`: refusals.py's steps, against any `Server`: this session, or the built server over its pipe.
//! - `score`: score.py's sets, made again, held to Python's sha256, judged and scored.

pub mod formula;
pub mod looks;
pub mod number;
pub mod score;
pub mod session;
pub mod tries;

pub use session::{call, Session};
