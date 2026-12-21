//! The drawing server's tests, in process: the refusals' tries and the four score sets, made against the server's own
//! session (the `drawing_server` crate, `server/session/`), from the data files in tries/ and given/.
//!
//! They are the Rattle twins of tests/refusals.py and tests/score.py, which were retired on 21 December 2026 once these
//! had matched them (README.md). Where a comment names refusals.py or score.py, it names what was ported, as it is in
//! git history.
//!
//! - `formula` (proved): the score, and that a checker that gives every board one answer scores 0.
//! - `tries`: the refusals' steps, against any `Server`: the server's session in process, or the built server over its
//!   pipe.
//! - `score`: the four sets, made again from the recorded draws, held to their recorded sha256, judged and scored.
//! - `label`: score.py's labelling geometry, `square` and `keeps`, in whole nanometres: each recorded label worked out
//!   again, and the boards made by hand in tries/score/keeps.json.

pub mod formula;
pub mod label;
pub mod number;
pub mod score;
pub mod tries;
