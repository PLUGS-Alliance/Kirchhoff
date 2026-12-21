//! Sums and small operations on rows of draws, in the order numpy does them, so that the two languages add the same
//! numbers in the same order and get the same bits.

/// numpy's pairwise sum of a contiguous row (numpy/_core/src/umath/loops_utils.h.src, `pairwise_sum`): eight running
/// sums in blocks of up to 128, halves above that.
pub fn pairwise(a: &[f64]) -> f64 {
    let n = a.len();
    if n < 8 {
        let mut res = -0.0;
        for x in a {
            res += *x;
        }
        return res;
    }
    if n <= 128 {
        let mut r = [0.0f64; 8];
        for j in 0..8 {
            r[j] = a[j];
        }
        let mut i = 8;
        while i < n - n % 8 {
            for j in 0..8 {
                r[j] += a[i + j];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        while i < n {
            res += a[i];
            i += 1;
        }
        return res;
    }
    let mut half = n / 2;
    half -= half % 8;
    pairwise(&a[..half]) + pairwise(&a[half..])
}

/// `x.sum(axis=1)` of a C-ordered array of `rows` rows.
pub fn row_sums(x: &[f64], rows: usize) -> Vec<f64> {
    let width = x.len() / rows;
    let mut out = Vec::with_capacity(rows);
    for i in 0..rows {
        out.push(0.0 + pairwise(&x[i * width..(i + 1) * width]));
    }
    out
}

pub fn full(n: usize, v: f64) -> Vec<f64> {
    vec![v; n]
}

pub fn mean_true(flags: &[bool]) -> f64 {
    let mut k = 0usize;
    for f in flags {
        if *f {
            k += 1;
        }
    }
    k as f64 / flags.len() as f64
}

pub fn max_of(x: &[f64]) -> f64 {
    let mut m = x[0];
    for v in x {
        if *v > m {
            m = *v;
        }
    }
    m
}

pub fn min_of(x: &[f64]) -> f64 {
    let mut m = x[0];
    for v in x {
        if *v < m {
            m = *v;
        }
    }
    m
}

/// Python's `round(x)` on a float: half to even, as numpy's `rint`.
pub fn rint(x: f64) -> f64 {
    x.round_ties_even()
}

/// The float remainder with the sign of the divisor, as numpy's `%` and Python's.
pub fn py_mod(a: f64, b: f64) -> f64 {
    let m = a % b;
    if m != 0.0 && ((m < 0.0) != (b < 0.0)) {
        m + b
    } else {
        m
    }
}
