//! The discrete Fourier transform of a list of any length: X[k] = sum over j of x[j] e^(-2 pi i j k / n), with no
//! scaling, as numpy's `fft.fft` and `fft.rfft` give it.
//!
//! The method is Cooley and Tukey's (1965): a length n = p m, with p its least prime factor, is p transforms of length
//! m, of the samples p apart, joined by twiddle factors. Each length the Bench uses is a product of small primes, or of
//! two primes: 40,000 = 2^6 5^4 for the loads' harmonics and 11,111 = 41 x 271 for the noise receiver's window. A prime
//! is summed directly. Every twiddle factor is read from one table of the n-th roots of unity; `index.rt` holds the
//! index arithmetic, proved to stay inside that table and inside each list.

mod index;

pub use index::{root_at, sample_at};

/// A complex number.
#[derive(Clone, Copy)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

pub fn complex(re: f64, im: f64) -> Complex {
    Complex { re, im }
}

fn times(a: Complex, b: Complex) -> Complex {
    Complex { re: a.re * b.re - a.im * b.im, im: a.re * b.im + a.im * b.re }
}

fn plus(a: Complex, b: Complex) -> Complex {
    Complex { re: a.re + b.re, im: a.im + b.im }
}

/// Its size, as C's `hypot` gives it.
pub fn size(a: Complex) -> f64 {
    a.re.hypot_nearest(a.im)
}

/// The least prime factor of n, for n of 2 or more.
fn least_factor(n: usize) -> usize {
    if n % 2 == 0 {
        return 2;
    }
    let mut p = 3;
    while p <= n / p {
        if n % p == 0 {
            return p;
        }
        p += 2;
    }
    n
}

/// The n-th roots of unity, e^(-2 pi i e / n) for e from 0 to n - 1. Each is worked out from the nearest of the
/// four points that are exact, so that the angle that sine and cosine are taken of is at most an eighth of a turn.
fn roots(n: usize) -> Vec<Complex> {
    let mut out = Vec::new();
    let mut e = 0;
    while e < n {
        let (c, s) = turn(e, n);
        out.push(Complex { re: c, im: -s });
        e += 1;
    }
    out
}

/// cos and sin of 2 pi e / n, with e < n: the angle from the nearest quarter turn, which is at most an eighth of a
/// turn, turned by that quarter with the symmetries of sine and cosine.
fn turn(e: usize, n: usize) -> (f64, f64) {
    let quarter = 2.0 * std::f64::consts::PI / 4.0;
    // The angle from the nearest multiple of a quarter turn, as a part of a turn: e/n - q/4, exactly in integers.
    let q = (4 * e + n / 2) / n;
    let rest = (4 * e) as f64 - (q * n) as f64;
    let angle = rest / (n as f64) * quarter;
    let (c, s) = (angle.cos_almost_nearest(), angle.sin_almost_nearest());
    match q % 4 {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

/// The transform of `x`, whose length is `table.len() / stride` and whose samples stand `step` apart in `whole`,
/// from `start`. `table` holds the roots of unity of the whole length.
fn transform(whole: &[Complex], start: usize, step: usize, n: usize, table: &[Complex], stride: usize) -> Vec<Complex> {
    let mut out = Vec::new();
    if n == 1 {
        out.push(whole[sample_at(start, 0, step, whole.len())]);
        return out;
    }
    let p = least_factor(n);
    let m = n / p;
    if p == n {
        // A prime length: the sum itself.
        let mut k = 0;
        while k < n {
            let mut sum = Complex { re: 0.0, im: 0.0 };
            let mut j = 0;
            while j < n {
                let w = table[root_at(j * k, n, stride, table.len())];
                sum = plus(sum, times(whole[sample_at(start, j, step, whole.len())], w));
                j += 1;
            }
            out.push(sum);
            k += 1;
        }
        return out;
    }
    // p transforms of length m: the r-th takes the samples r, r + p, r + 2p, ...
    let mut parts = Vec::new();
    let mut r = 0;
    while r < p {
        parts.push(transform(whole, start + r * step, step * p, m, table, stride * p));
        r += 1;
    }
    let mut k = 0;
    while k < n {
        let mut sum = parts[0][k % m];
        let mut r = 1;
        while r < p {
            let w = table[root_at(r * k, n, stride, table.len())];
            sum = plus(sum, times(parts[r][k % m], w));
            r += 1;
        }
        out.push(sum);
        k += 1;
    }
    out
}

/// The transform of a complex list.
pub fn fft(x: &[Complex]) -> Vec<Complex> {
    if x.len() == 0 {
        return Vec::new();
    }
    let table = roots(x.len());
    transform(x, 0, 1, x.len(), &table, 1)
}

/// The transform of a real list, from k = 0 to n / 2, as numpy's `fft.rfft` gives it.
pub fn rfft(x: &[f64]) -> Vec<Complex> {
    let mut whole = Vec::new();
    for value in x {
        whole.push(Complex { re: *value, im: 0.0 });
    }
    let all = fft(&whole);
    let mut out = Vec::new();
    let mut k = 0;
    while k < all.len() && k <= x.len() / 2 {
        out.push(all[k]);
        k += 1;
    }
    out
}

/// The frequency of each of `rfft`'s bins, for n samples `step` apart, as numpy's `fft.rfftfreq` gives it.
pub fn rfftfreq(n: usize, step: f64) -> Vec<f64> {
    let each = 1.0 / ((n as f64) * step);
    let mut out = Vec::new();
    let mut k = 0;
    while k <= n / 2 {
        out.push((k as f64) * each);
        k += 1;
    }
    out
}

#[cfg(test)]
fn direct(x: &[Complex]) -> Vec<Complex> {
    let n = x.len();
    let mut out = Vec::new();
    let mut k = 0;
    while k < n {
        let mut sum = Complex { re: 0.0, im: 0.0 };
        let mut j = 0;
        while j < n {
            let (c, s) = turn((j * k) % n, n);
            sum = plus(sum, times(x[j], Complex { re: c, im: -s }));
            j += 1;
        }
        out.push(sum);
        k += 1;
    }
    out
}

#[cfg(test)]
fn sample(n: usize) -> Vec<Complex> {
    let mut out = Vec::new();
    let mut seed: u64 = 12345;
    let mut j = 0;
    while j < n {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let a = ((seed >> 11) as f64) / 9007199254740992.0 - 0.5;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let b = ((seed >> 11) as f64) / 9007199254740992.0 - 0.5;
        out.push(Complex { re: a, im: b });
        j += 1;
    }
    out
}

#[test]
fn agrees_with_the_sum_itself() {
    for n in [1usize, 2, 3, 4, 5, 6, 8, 12, 25, 30, 41, 64, 100, 123] {
        let x = sample(n);
        let (quick, slow) = (fft(&x), direct(&x));
        let mut k = 0;
        while k < n {
            let off = size(Complex { re: quick[k].re - slow[k].re, im: quick[k].im - slow[k].im });
            assert!(off < 1e-12 * (n as f64));
            k += 1;
        }
    }
}

#[test]
fn a_cosine_lands_in_its_bin() {
    let n = 40;
    let mut x = Vec::new();
    let mut j = 0;
    while j < n {
        let (c, _) = turn((3 * j) % n, n);
        x.push(c);
        j += 1;
    }
    let got = rfft(&x);
    assert!(got.len() == 21);
    assert!((got[3].re - 20.0).abs() < 1e-12);
    assert!(size(got[2]) < 1e-12 && size(got[4]) < 1e-12);
}

#[test]
fn the_bins_frequencies() {
    let f = rfftfreq(11111, 2e-8);
    assert!(f.len() == 5556);
    assert!(f[1] == 1.0 / (11111.0 * 2e-8));
}
