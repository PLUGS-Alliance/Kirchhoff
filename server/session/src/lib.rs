//! The drawing server's session: one board, its log, and the calls an agent makes on it. The server (`server/src/
//! main.rs`) is this crate with standard input and output around it, and the tests in `server_tests/` call the same
//! code in process.
//!
//! - `session` (proved): a call refused by the rules leaves the session as it was; no refused call changes the board
//!   or the log; and a call adds at most one line to the log.
//! - `dispatch`: each tool, as a call to `drawing::api`, and the replay of a log.
//! - `protocol`: the MCP messages, one line in and at most one line out.
//! - `files`: the only code here that touches the disk.

pub mod dispatch;
mod files;
pub mod protocol;
pub mod session;

pub use session::{call, Refusal, Session};

/// Opens a board's session from its log, as the server does when it starts: a log that isn't there is a board not yet
/// begun, and every line of one that is goes through the same API again.
pub fn open(path: String) -> Result<Session, String> {
    let log = match files::read(&path) {
        Some(log) => log,
        None => return Err(format!("couldn't read {}", path)),
    };
    let design = match dispatch::replay(&log) {
        Ok(design) => design,
        Err(fault) => return Err(format!("{}: {}", path, fault)),
    };
    Ok(Session { path, on_disk: true, design, log: Vec::new(), written: Vec::new() })
}

/// A session with no board, whose log and files are only held here: for the tests.
pub fn held(path: &str) -> Session {
    Session { path: String::from(path), on_disk: false, design: None, log: Vec::new(), written: Vec::new() }
}
