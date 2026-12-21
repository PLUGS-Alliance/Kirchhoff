//! The `Draw` trait, which is all a stage asks of its random numbers, and its one generator, xoshiro256**.

use crate::normal::ndtri;
use crate::words;

/// 2^-53, the step between two uniform doubles.
pub const TWO_53: f64 = 1.1102230246251565e-16;

/// A stream of 64-bit words, and the numbers made from them. Each method takes the words it needs in order, one word
/// for each value but in `below`, which may reject some, as `stages/draw.py` does.
pub trait Draw {
    fn next_u64(&mut self) -> u64;

    /// Uniform in [0, 1): the top 53 bits of a word, times 2^-53 (Blackman and Vigna, section 10).
    fn random(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * TWO_53
    }

    /// low + (high - low) u.
    fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.random()
    }

    /// Uniform in (0, 1), never 0 or 1: (2 k + 1) 2^-53 from the top 52 bits k of a word.
    fn open(&mut self) -> f64 {
        ((self.next_u64() >> 12) * 2 + 1) as f64 * TWO_53
    }

    /// A standard normal draw: AS 241 at an open uniform.
    fn standard_normal(&mut self) -> f64 {
        ndtri(self.open())
    }

    /// loc + scale z.
    fn normal(&mut self, loc: f64, scale: f64) -> f64 {
        loc + scale * self.standard_normal()
    }

    /// An integer in [0, n), without bias: Lemire's multiply-and-shift with rejection (D. Lemire, "Fast random integer
    /// generation in an interval", ACM Transactions on Modeling and Computer Simulation 29(1), 2019, algorithm 5).
    fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0);
        let mut m = (self.next_u64() as u128) * (n as u128);
        let mut low = m as u64;
        if low < n {
            let floor = n.wrapping_neg() % n;
            while low < floor {
                m = (self.next_u64() as u128) * (n as u128);
                low = m as u64;
            }
        }
        (m >> 64) as u64
    }

    /// An integer in [low, high).
    fn integers(&mut self, low: i64, high: i64) -> i64 {
        low + self.below((high - low) as u64) as i64
    }

    /// The index of one of `count` items.
    fn choice(&mut self, count: usize) -> usize {
        self.below(count as u64) as usize
    }

    fn randoms(&mut self, n: usize) -> Vec<f64> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.random());
        }
        out
    }

    fn uniforms(&mut self, low: f64, high: f64, n: usize) -> Vec<f64> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.uniform(low, high));
        }
        out
    }

    fn normals(&mut self, n: usize) -> Vec<f64> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.standard_normal());
        }
        out
    }
}

/// xoshiro256** (D. Blackman and S. Vigna, ACM Transactions on Mathematical Software 47(4), 2021).
#[derive(Clone)]
pub struct Xoshiro {
    pub state: (u64, u64, u64, u64),
}

impl Xoshiro {
    /// The stream of a seed: its state is four words of SplitMix64 from the seed.
    pub fn new(seed: u64) -> Xoshiro {
        Xoshiro { state: words::seeded(seed) }
    }

    /// The stream of a seed and a salt: SplitMix64 from FNV-1a of the text `seed:salt`, as `Context.rng` names a part.
    pub fn salted(seed: u64, salt: &str) -> Xoshiro {
        let text = format!("{}:{}", seed, salt);
        Xoshiro::new(words::fnv1a(text.as_bytes()))
    }
}

impl Draw for Xoshiro {
    fn next_u64(&mut self) -> u64 {
        let out = words::scramble(self.state.1);
        self.state = words::advance(self.state);
        out
    }
}
