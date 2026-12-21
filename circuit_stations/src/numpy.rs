//! The few numpy methods that the stations use, written to give numpy's own doubles (numpy 2.3): its pairwise sum,
//! the trapezoid rule, linear interpolation, evenly spaced points, binary search and running sums. Each says which
//! numpy function it follows; the order of the operations is numpy's, so the roundings are the same.

/// numpy's pairwise sum of a contiguous list (`pairwise_sum_DOUBLE`): below 8 values one by one; up to 128 in eight
/// running sums; above that, the two halves, cut at a multiple of 8.
pub fn sum(x: &[f64]) -> f64 {
    pairwise(x, 0, x.len())
}

fn pairwise(x: &[f64], start: usize, n: usize) -> f64 {
    if n < 8 {
        let mut res = 0.0;
        let mut i = 0;
        while i < n {
            res += x[start + i];
            i += 1;
        }
        return res;
    }
    if n <= 128 {
        let mut r = [0.0f64; 8];
        let mut j = 0;
        while j < 8 {
            r[j] = x[start + j];
            j += 1;
        }
        let mut i = 8;
        while i < n - n % 8 {
            let mut j = 0;
            while j < 8 {
                r[j] += x[start + i + j];
                j += 1;
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        while i < n {
            res += x[start + i];
            i += 1;
        }
        return res;
    }
    let mut half = n / 2;
    half -= half % 8;
    pairwise(x, start, half) + pairwise(x, start + half, n - half)
}

/// `np.mean`: the pairwise sum over the count.
pub fn mean(x: &[f64]) -> f64 {
    sum(x) / (x.len() as f64)
}

/// `np.trapezoid(y, x)`: each step's width times the mean of its ends, as `d * (y[1:] + y[:-1]) / 2.0`, summed
/// pairwise.
pub fn trapezoid(y: &[f64], x: &[f64]) -> f64 {
    let mut parts = Vec::new();
    let mut i = 1;
    while i < y.len() && i < x.len() {
        parts.push((x[i] - x[i - 1]) * (y[i] + y[i - 1]) / 2.0);
        i += 1;
    }
    sum(&parts)
}

const LIKELY_IN_CACHE_SIZE: usize = 8;

/// numpy's `binary_search_with_guess`: the place j with arr[j] <= key < arr[j + 1], -1 below the first and `len`
/// above the last, looked for first near `guess`.
fn search_with_guess(key: f64, arr: &[f64], guess: usize) -> isize {
    let len = arr.len();
    if key > arr[len - 1] {
        return len as isize;
    }
    if key < arr[0] {
        return -1;
    }
    if len <= 4 {
        let mut i = 1;
        while i < len && key >= arr[i] {
            i += 1;
        }
        return i as isize - 1;
    }
    let mut guess = guess;
    if guess > len - 3 {
        guess = len - 3;
    }
    if guess < 1 {
        guess = 1;
    }
    let mut imin = 0;
    let mut imax = len;
    if key < arr[guess] {
        if key < arr[guess - 1] {
            imax = guess - 1;
            if guess > LIKELY_IN_CACHE_SIZE && key >= arr[guess - LIKELY_IN_CACHE_SIZE] {
                imin = guess - LIKELY_IN_CACHE_SIZE;
            }
        } else {
            return guess as isize - 1;
        }
    } else if key < arr[guess + 1] {
        return guess as isize;
    } else if key < arr[guess + 2] {
        return guess as isize + 1;
    } else {
        imin = guess + 2;
        if guess + LIKELY_IN_CACHE_SIZE + 1 < len && key < arr[guess + LIKELY_IN_CACHE_SIZE] {
            imax = guess + LIKELY_IN_CACHE_SIZE;
        }
    }
    while imin < imax {
        let imid = imin + ((imax - imin) >> 1);
        if key >= arr[imid] {
            imin = imid + 1;
        } else {
            imax = imid;
        }
    }
    imin as isize - 1
}

/// `np.interp(x, xp, fp)`, as numpy's `arr_interp` works it out.
pub fn interp(x: &[f64], xp: &[f64], fp: &[f64]) -> Vec<f64> {
    let mut out = Vec::new();
    let len = xp.len();
    if len == 0 || fp.len() != len {
        return out;
    }
    let (left, right) = (fp[0], fp[len - 1]);
    if len == 1 {
        for value in x {
            out.push(if *value < xp[0] { left } else if *value > xp[0] { right } else { fp[0] });
        }
        return out;
    }
    let mut j: isize = 0;
    for value in x {
        let key = *value;
        if key.is_nan() {
            out.push(key);
            continue;
        }
        j = search_with_guess(key, xp, if j < 0 { 0 } else { j as usize });
        if j == -1 {
            out.push(left);
        } else if j == len as isize {
            out.push(right);
        } else if j == len as isize - 1 {
            out.push(fp[j as usize]);
        } else {
            let at = j as usize;
            if xp[at] == key {
                out.push(fp[at]);
            } else {
                let slope = (fp[at + 1] - fp[at]) / (xp[at + 1] - xp[at]);
                let mut got = slope * (key - xp[at]) + fp[at];
                if got.is_nan() {
                    got = slope * (key - xp[at + 1]) + fp[at + 1];
                    if got.is_nan() && fp[at] == fp[at + 1] {
                        got = fp[at];
                    }
                }
                out.push(got);
            }
        }
    }
    out
}

/// `np.linspace(start, stop, num)`: i * step + start, and the last is `stop` itself.
pub fn linspace(start: f64, stop: f64, num: usize) -> Vec<f64> {
    let mut out = Vec::new();
    if num == 0 {
        return out;
    }
    let div = if num > 1 { (num - 1) as f64 } else { 1.0 };
    let delta = stop - start;
    let step = delta / div;
    let mut i = 0;
    while i < num {
        let y = if step == 0.0 { (i as f64) / div * delta } else { (i as f64) * step };
        out.push(y + start);
        i += 1;
    }
    if num > 1 {
        out[num - 1] = stop;
    }
    out
}

/// `np.arange(start, stop, step)` of floats: ceil((stop - start) / step) values, the i-th start + i * delta with
/// delta = (start + step) - start, as numpy's `DOUBLE_fill` makes them.
pub fn arange(start: f64, stop: f64, step: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let count = ((stop - start) / step).ceil();
    if !(count > 0.0) {
        return out;
    }
    let count = count as usize;
    let delta = (start + step) - start;
    out.push(start);
    if count > 1 {
        out.push(start + step);
    }
    let mut i = 2;
    while i < count {
        out.push(start + (i as f64) * delta);
        i += 1;
    }
    out
}

/// `np.searchsorted(a, v)`: the first place whose value is not below v, in a list that rises.
pub fn searchsorted(a: &[f64], v: f64) -> usize {
    let (mut low, mut high) = (0, a.len());
    while low < high {
        let mid = low + (high - low) / 2;
        if a[mid] < v {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low
}

fn bigger(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a >= b { a } else { b }
}

/// `np.maximum(a, b)` of two numbers: NaN wins.
pub fn maximum(a: f64, b: f64) -> f64 {
    bigger(a, b)
}

/// `np.minimum(a, b)` of two numbers: NaN wins.
pub fn minimum(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a <= b { a } else { b }
}

/// `np.maximum.reduceat(x, cuts)`.
pub fn max_reduceat(x: &[f64], cuts: &[usize]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < cuts.len() {
        let start = cuts[k];
        let end = if k + 1 < cuts.len() { cuts[k + 1] } else { x.len() };
        let mut most = x[start];
        if start < end {
            let mut i = start + 1;
            while i < end {
                most = bigger(most, x[i]);
                i += 1;
            }
        }
        out.push(most);
        k += 1;
    }
    out
}

/// `np.max`: NaN wins. An empty list is numpy's ValueError.
pub fn max(x: &[f64]) -> Result<f64, String> {
    if x.is_empty() {
        return Err(String::from("ValueError: zero-size array to reduction operation maximum which has no identity"));
    }
    let mut most = x[0];
    for value in x {
        most = bigger(most, *value);
    }
    Ok(most)
}

pub fn min(x: &[f64]) -> Result<f64, String> {
    if x.is_empty() {
        return Err(String::from("ValueError: zero-size array to reduction operation minimum which has no identity"));
    }
    let mut least = x[0];
    for value in x {
        if value.is_nan() || least.is_nan() {
            least = f64::NAN;
        } else if *value < least {
            least = *value;
        }
    }
    Ok(least)
}

/// `np.argmax`: the first place of the largest; a NaN is the largest.
pub fn argmax(x: &[f64]) -> usize {
    let mut at = 0;
    let mut k = 1;
    while k < x.len() {
        if x[at].is_nan() {
            return at;
        }
        if x[k] > x[at] || x[k].is_nan() {
            at = k;
        }
        k += 1;
    }
    at
}

/// The values whose place `keep` marks.
pub fn kept(x: &[f64], keep: &[bool]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < x.len() && k < keep.len() {
        if keep[k] {
            out.push(x[k]);
        }
        k += 1;
    }
    out
}

/// The largest size, `float(np.max(np.abs(x)))`.
pub fn most_size(x: &[f64]) -> Result<f64, String> {
    let mut sizes = Vec::new();
    for value in x {
        sizes.push(value.abs());
    }
    max(&sizes)
}

#[test]
fn sums_as_numpy_does() {
    let mut x = Vec::new();
    let mut k = 0;
    while k < 1000 {
        x.push(1.0 / ((k + 1) as f64));
        k += 1;
    }
    // np.sum(1 / np.arange(1, 1001)) and np.trapezoid of it over np.arange(1000) * 0.1.
    assert!(sum(&x) == 7.485470860550345);
    let mut t = Vec::new();
    let mut k = 0;
    while k < 1000 {
        t.push((k as f64) * 0.1);
        k += 1;
    }
    assert!(trapezoid(&x, &t) == 0.6984970860550346);
}

#[test]
fn spaces_points_as_numpy_does() {
    let points = linspace(0.0, 1.0 / 120.0, 20001);
    assert!(points[20000] == 1.0 / 120.0);
    assert!(points[7] == 7.0 * (1.0 / 120.0 / 20000.0) + 0.0);
    let steps = arange(0.001, 0.00833, 2e-8);
    assert!(steps.len() == 366500);
    let found = interp(&[0.5, 1.5, 3.0, -1.0], &[0.0, 1.0, 2.0], &[0.0, 10.0, 30.0]);
    assert!(found[0] == 5.0 && found[1] == 20.0 && found[2] == 30.0 && found[3] == 0.0);
    assert!(searchsorted(&[1.0, 2.0, 2.0, 3.0], 2.0) == 1);
}
