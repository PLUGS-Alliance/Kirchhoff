//! Neutral measures of a net list, a routed board and a program. An agent can ask for them, and nothing scores them.
//!
//! This is the core, and it is pure: it is given texts and values and returns numbers. What each measure means, where
//! its definition is from and what it is and isn't known to predict are written once, in `measures.json`; the program
//! in `cli/` reads them from there. See README.md.

pub mod answer;
pub mod board;
pub mod code;
pub mod cut;
pub mod flat;
pub mod nets;
pub mod predict;

#[cfg(test)]
mod tests;

/// What a measure came to. `low` and `high` hold the true value where the method can't settle it; `None` there means
/// that nothing here bounds it on that side.
#[derive(Clone)]
pub struct Reading {
    pub name: &'static str,
    /// `None` if it is not known; then `how` says why.
    pub value: Option<f64>,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub mark: &'static str,
    /// The way this one was got: a count, or a search with its seed and tries.
    pub how: String,
}

impl Reading {
    /// A plain count or sum: known, with no range.
    pub fn counted(name: &'static str, value: f64) -> Reading {
        Reading { name, value: Some(value), low: Some(value), high: Some(value), mark: "K", how: String::from("counted") }
    }

    pub fn unknown(name: &'static str, why: &str) -> Reading {
        Reading { name, value: None, low: None, high: None, mark: "?", how: format!("not known: {}", why) }
    }
}
