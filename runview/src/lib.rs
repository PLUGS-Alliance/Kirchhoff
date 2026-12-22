//! One Bench run, one result: the run's files gathered into one bundle, and the page that shows it.
//!
//! A run is a request (`runs/<id>/request.json`) and the files that the stations, the stages and the twin wrote for
//! it. This core reads those files' texts, never a disk: the command line (cli/main.rs) reads them and hands them in,
//! each with its path and sha256. It works out:
//!
//! - the integrated score, half "did every gate hold" and half the stages' scores weighted by the dollars each puts
//!   at stake (score.rs);
//! - which findings stand on each part, each net and each block of the schematic, so that a test leads to the parts
//!   it judged and a part to the tests that judged it (bundle.rs);
//! - the board's parts as rectangles, from the drawing server's log (board.rs);
//! - a window of each trace, cut down to a number of points a phone can draw (trace.rs);
//! - the page: the template with the bundle in it, its `<` guarded by page_safe's proved `guard` (page.rs).
//!
//! Code holds methods, files hold facts (DATA-MODEL.md): which files a run reads is the request's; the window of a
//! trace, the number of points and the stage that the design's own score stands for are runview/runview.json's; the
//! stage weights are a dated file under runview/weights/.

pub mod board;
pub mod bundle;
pub mod page;
pub mod plan;
pub mod score;
pub mod trace;
pub mod util;

#[cfg(test)]
mod tests;

pub use bundle::{compose, Input};
