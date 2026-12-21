//! The transform against numpy's (2.3, pocketfft) on the decks' own waveforms, from the reference design:
//!
//! - the current that the loads station analyses at full load: 20,000 points of half a mains cycle, and their
//!   mirror, 40,000 in all (2^6 5^4); numpy's first 64 bins;
//! - one window of the noise receiver on the live line: 11,111 points (41 x 271), already weighted by the
//!   receiver's Gaussian window; all of numpy's 5,556 bins.
//!
//! Each file holds little-endian doubles in hex, cut into pieces of 32,000 characters (see `joined`), as
//! fft/README.md says they were made. A bin agrees when it is within 1e-12 of the largest bin's size.

use fft::{rfft, size, Complex};

/// A file kept in pieces, joined again: Rattle proves a function more easily when no string in it is long.
macro_rules! joined {
    ($($piece:expr),+) => {{
        let mut whole = String::new();
        $(whole.push_str($piece);)+
        whole
    }};
}

fn nibble(c: u8) -> u64 {
    if c >= b'a' {
        (c - b'a' + 10) as u64
    } else {
        (c - b'0') as u64
    }
}

fn doubles(hex: &str) -> Vec<f64> {
    let bytes = hex.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at + 16 <= bytes.len() {
        let mut bits: u64 = 0;
        let mut b = 0;
        while b < 8 {
            let byte = (nibble(bytes[at + 2 * b]) << 4) | nibble(bytes[at + 2 * b + 1]);
            bits |= byte << (8 * b);
            b += 1;
        }
        out.push(f64::from_bits(bits));
        at += 16;
    }
    out
}

fn pairs(values: &[f64]) -> Vec<Complex> {
    let mut out = Vec::new();
    let mut k = 0;
    while k + 1 < values.len() {
        out.push(Complex { re: values[k], im: values[k + 1] });
        k += 2;
    }
    out
}

/// The largest gap between two lists of bins, over the largest bin's size.
fn worst_gap(got: &[Complex], want: &[Complex]) -> f64 {
    let mut largest = 0.0;
    for bin in want {
        let s = size(*bin);
        if s > largest {
            largest = s;
        }
    }
    let mut worst = 0.0;
    let mut k = 0;
    while k < want.len() && k < got.len() {
        let gap = size(Complex { re: got[k].re - want[k].re, im: got[k].im - want[k].im });
        if gap > worst {
            worst = gap;
        }
        k += 1;
    }
    worst / largest
}

fn loads_half() -> Vec<f64> {
    doubles(joined!(
        include_str!("loads_half.hex.part1"),
        include_str!("loads_half.hex.part2"),
        include_str!("loads_half.hex.part3"),
        include_str!("loads_half.hex.part4"),
        include_str!("loads_half.hex.part5"),
        include_str!("loads_half.hex.part6"),
        include_str!("loads_half.hex.part7"),
        include_str!("loads_half.hex.part8"),
        include_str!("loads_half.hex.part9"),
        include_str!("loads_half.hex.part10")
    ).as_str())
}

fn loads_bins() -> Vec<Complex> {
    pairs(&doubles(include_str!("loads_bins.hex.part1")))
}

fn noise_window() -> Vec<f64> {
    doubles(joined!(
        include_str!("noise_window.hex.part1"),
        include_str!("noise_window.hex.part2"),
        include_str!("noise_window.hex.part3"),
        include_str!("noise_window.hex.part4"),
        include_str!("noise_window.hex.part5"),
        include_str!("noise_window.hex.part6")
    ).as_str())
}

fn noise_bins() -> Vec<Complex> {
    pairs(&doubles(joined!(
        include_str!("noise_bins.hex.part1"),
        include_str!("noise_bins.hex.part2"),
        include_str!("noise_bins.hex.part3"),
        include_str!("noise_bins.hex.part4"),
        include_str!("noise_bins.hex.part5"),
        include_str!("noise_bins.hex.part6")
    ).as_str()))
}

#[test]
fn the_loads_harmonics_are_numpys() {
    let half = loads_half();
    assert!(half.len() == 20000);
    let mut whole = half.clone();
    for value in &half {
        whole.push(-*value);
    }
    let got = rfft(&whole);
    assert!(got.len() == 20001);
    let want = loads_bins();
    assert!(want.len() == 64);
    assert!(worst_gap(&got, &want) < 1e-12);
}

#[test]
fn the_noise_window_is_numpys() {
    let window = noise_window();
    assert!(window.len() == 11111);
    let got = rfft(&window);
    let want = noise_bins();
    assert!(got.len() == 5556 && want.len() == 5556);
    assert!(worst_gap(&got, &want) < 1e-12);
}
