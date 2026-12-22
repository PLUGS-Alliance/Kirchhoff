//! A lateral on its own for a window of time, for machines that are far apart.
//!
//! Each second a lateral needs one number from outside: what the other laterals' loads drop at its head. Asking for it
//! every second would cost a round trip a second. So a lateral takes a guess at the whole window's numbers, runs the
//! window alone, and says what it drew at each second. From all the answers comes a better guess. When a guess comes
//! back unchanged, the window is what the feeder run in step would have given, bit for bit, because a second's load
//! depends only on the voltage of the second before. Each round settles at least one more second, so it always ends.
//! This is waveform relaxation (Lelarasmee, Ruehli and Sangiovanni-Vincentelli, 1982).

use crate::case::*;
use crate::run::Part;

/// What the load of lateral `j` drops at the head of lateral `l`.
pub fn drop_at(c: &[i64], l: usize, j: usize, p: i64, q: i64) -> i64 {
    let shared = (if l < j { l } else { j }) as i64 + 1;
    shared * (c[R_BACK] * p + c[X_BACK] * q)
}

/// Runs lateral `l`, which is all of `part`, from second `from`, for as many seconds as `others` has guesses. Gives its
/// load at each second.
pub fn window(case: &Case, part: &mut Part, l: usize, from: i64, others: &[i64]) -> (Vec<i64>, Vec<i64>) {
    let mut ps = Vec::with_capacity(others.len());
    let mut qs = Vec::with_capacity(others.len());
    for k in 0..others.len() {
        part.homes(case, from + k as i64);
        let (p, q) = part.total(0, case.depth);
        let head = case.shared[SOURCE] - others[k] - drop_at(&case.shared, l, l, p, q);
        part.lateral(case, 0, head);
        part.mark();
        ps.push(p);
        qs.push(q);
    }
    (ps, qs)
}

/// The next guess for lateral `l`, from every lateral's load at each second.
pub fn others(case: &Case, l: usize, ps: &[Vec<i64>], qs: &[Vec<i64>], seconds: usize) -> Vec<i64> {
    let mut out = vec![0; seconds];
    for j in 0..case.laterals {
        if j != l {
            for k in 0..seconds {
                out[k] += drop_at(&case.shared, l, j, ps[j][k], qs[j][k]);
            }
        }
    }
    out
}
