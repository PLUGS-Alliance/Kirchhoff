//! The integrated score of one run: Score = 1/2 A + 1/2 Q.
//!
//! - A is 1 when no gate fails, at any stage and under any profile, and 0 when one does.
//! - Q is the mean of the stages' scores S, each weighted by W, the dollars the stage puts at stake.
//!
//! This is the formula of PLUGS's scoring explainer of 21 December 2026 (plugs, branch bench-scoring-explainer,
//! research/2026-12-21-bench-scoring-explainer.md and bench/weighting/stages.py). The weights are a dated file, never
//! a figure here. A stage's S is held between 0 and 1. Points lost at a stage are 1/2 x its share x (1 - S): the
//! score it would gain if that stage alone were perfect.

/// One stage as the score reads it.
pub struct Stage {
    pub stage: i64,
    pub s: f64,
    /// The stage's weight W, in any unit: only the shares count.
    pub w: f64,
}

pub struct Row {
    pub stage: i64,
    pub s: f64,
    pub share: f64,
    pub points: f64,
}

pub struct Composite {
    pub a: f64,
    pub q: f64,
    pub score: f64,
    /// The score with every gate held and the same stage scores: what fixing the failed gates alone would give.
    pub held: f64,
    pub rows: Vec<Row>,
}

/// `x` held between 0 and 1; anything that is not a number counts as 0.
pub fn unit(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}

pub fn composite(stages: &[Stage], gates_held: bool) -> Composite {
    let mut total = 0.0;
    for s in stages {
        if s.w > 0.0 {
            total += s.w;
        }
    }
    let mut q = 0.0;
    let mut rows = Vec::new();
    for s in stages {
        let w = if s.w > 0.0 { s.w } else { 0.0 };
        let share = if total > 0.0 { w / total } else { 0.0 };
        let held = unit(s.s);
        q += share * held;
        rows.push(Row { stage: s.stage, s: held, share: share, points: 0.5 * share * (1.0 - held) });
    }
    let q = unit(q);
    let a = if gates_held { 1.0 } else { 0.0 };
    Composite { a: a, q: q, score: 0.5 * a + 0.5 * q, held: 0.5 + 0.5 * q, rows: rows }
}
