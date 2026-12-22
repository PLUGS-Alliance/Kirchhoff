//! The feeder's voltages from its loads, by the linear method that the Bench's stage 7 uses: each stretch of wire drops
//! R P + X Q over the nominal voltage squared, with no losses. A backbone runs from the substation, one lateral leaves
//! it at each node, and transformers sit along each lateral.
//!
//! Voltages stay in 2^-44 of nominal until a home reads one, so nothing is rounded on the way down. That is why a walk
//! down the wires and a product with a whole matrix give the same bits.

use crate::case::*;

pub const DOWN: u32 = 24;

/// The voltage at the head of each lateral, from each lateral's total load.
pub fn backbone(c: &[i64], p: &[i64], q: &[i64], heads: &mut [i64]) {
    let n = heads.len();
    let (mut fp, mut fq) = (0, 0);
    let mut k = n;
    while k > 0 {
        k -= 1;
        fp += p[k];
        fq += q[k];
        heads[k] = c[R_BACK] * fp + c[X_BACK] * fq;
    }
    let mut v = c[SOURCE];
    let mut k = 0;
    while k < n {
        v -= heads[k];
        heads[k] = v;
        k += 1;
    }
}

/// The voltage at each transformer of one lateral, as its homes read it, from the lateral's head.
pub fn lateral(c: &[i64], head: i64, p: &[i64], q: &[i64], out: &mut [i64]) {
    let n = out.len();
    let (mut fp, mut fq) = (0, 0);
    let mut k = n;
    while k > 0 {
        k -= 1;
        fp += p[k];
        fq += q[k];
        out[k] = c[R_LATERAL] * fp + c[X_LATERAL] * fq;
    }
    let mut v = head;
    let mut k = 0;
    while k < n {
        v -= out[k];
        out[k] = (v - c[R_LAST] * p[k] - c[X_LAST] * q[k]) >> DOWN;
        k += 1;
    }
}

/// The whole feeder as one matrix: row k, column j holds what a watt (and a var) at transformer j drops at k.
pub fn matrix(case: &Case) -> (Vec<i64>, Vec<i64>) {
    let c = &case.shared;
    let n = case.transformers();
    let (mut r, mut x) = (vec![0; n * n], vec![0; n * n]);
    for k in 0..n {
        for j in 0..n {
            let (kl, kd, jl, jd) = (k / case.depth, k % case.depth, j / case.depth, j % case.depth);
            let back = (if kl < jl { kl } else { jl }) as i64 + 1;
            let along = if kl == jl { (if kd < jd { kd } else { jd }) as i64 + 1 } else { 0 };
            let own = if k == j { 1 } else { 0 };
            r[k * n + j] = c[R_BACK] * back + c[R_LATERAL] * along + c[R_LAST] * own;
            x[k * n + j] = c[X_BACK] * back + c[X_LATERAL] * along + c[X_LAST] * own;
        }
    }
    (r, x)
}

/// The voltages by the matrix.
pub fn by_matrix(c: &[i64], r: &[i64], x: &[i64], p: &[i64], q: &[i64], out: &mut [i64]) {
    let n = out.len();
    for k in 0..n {
        let mut drop = 0;
        for j in 0..n {
            drop += r[k * n + j] * p[j] + x[k * n + j] * q[j];
        }
        out[k] = (c[SOURCE] - drop) >> DOWN;
    }
}
