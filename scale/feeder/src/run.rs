//! Some of a feeder's transformers with their homes, and the runs made of them.

use crate::case::*;
use crate::grid;
use crate::home;

/// A run of neighbouring transformers: the piece that one thread, one Worker or one block of a GPU holds.
#[derive(Clone)]
pub struct Part {
    /// Its first transformer, counted over all feeders, and how many it has.
    pub first: usize,
    pub s: Vec<i64>,
    pub volts: Vec<i64>,
    pub p: Vec<i64>,
    pub q: Vec<i64>,
    /// A running hash of each transformer's voltage at every second, so that a difference at any moment shows at the end.
    pub hash: Vec<u64>,
}

impl Part {
    pub fn new(case: &Case, feeder: usize, first: usize, count: usize) -> Part {
        let first = feeder * case.transformers() + first;
        let from = first * case.homes * S;
        let mut s = Vec::with_capacity(count * case.homes * S);
        for k in 0..count * case.homes * S {
            s.push(case.start[from + k]);
        }
        let nominal = case.shared[SOURCE] >> grid::DOWN;
        Part { first, s, volts: vec![nominal; count], p: vec![0; count], q: vec![0; count], hash: vec![FOLD_START; count] }
    }

    /// Every home's second `t`, and each transformer's load.
    pub fn homes(&mut self, case: &Case, t: i64) {
        let minute = (t / 60) as usize % MINUTES * M;
        let row = &case.minutes[minute..minute + M];
        for k in 0..self.volts.len() {
            let (mut p, mut q) = (0, 0);
            for h in 0..case.homes {
                let own = ((self.first + k) * case.homes + h) * P;
                let at = (k * case.homes + h) * S;
                let (dp, dq) =
                    home::step(&case.shared, row, &case.own[own..own + P], &mut self.s[at..at + S], t, self.volts[k]);
                p += dp;
                q += dq;
            }
            self.p[k] = p;
            self.q[k] = q;
        }
    }

    pub fn total(&self, from: usize, count: usize) -> (i64, i64) {
        let (mut p, mut q) = (0, 0);
        for k in from..from + count {
            p += self.p[k];
            q += self.q[k];
        }
        (p, q)
    }

    /// The voltages of the lateral that starts at this part's transformer `from`, from the voltage at its head.
    pub fn lateral(&mut self, case: &Case, from: usize, head: i64) {
        let to = from + case.depth;
        grid::lateral(&case.shared, head, &self.p[from..to], &self.q[from..to], &mut self.volts[from..to]);
    }

    pub fn mark(&mut self) {
        for k in 0..self.volts.len() {
            self.hash[k] = fold(self.hash[k], self.volts[k]);
        }
    }

    /// Folds this part into a digest. Parts folded in order give the digest of the whole.
    pub fn close(&self, digest: u64) -> u64 {
        let mut d = digest;
        let n = self.volts.len();
        let each = self.s.len() / n;
        for k in 0..n {
            d = fold(d, self.hash[k] as i64);
            for i in 0..each {
                d = fold(d, self.s[k * each + i]);
            }
        }
        d
    }
}

/// What a feeder's run says, all in whole numbers.
#[derive(Clone)]
pub struct Said {
    pub digest: u64,
    /// The most and the least that the feeder drew in one second, W.
    pub peak: i64,
    pub trough: i64,
    /// The least and the most voltage at any transformer, 2^-20 of nominal.
    pub low: i64,
    pub high: i64,
    pub trips: i64,
    pub joules: i64,
}

/// One feeder on one thread, by a walk down the wires, or by the whole matrix.
pub fn whole(case: &Case, feeder: usize, steps: i64, matrix: bool) -> Said {
    let n = case.transformers();
    let mut part = Part::new(case, feeder, 0, n);
    let (r, x) = if matrix { grid::matrix(case) } else { (Vec::new(), Vec::new()) };
    let (mut lp, mut lq, mut heads) = (vec![0; case.laterals], vec![0; case.laterals], vec![0; case.laterals]);
    let mut said = Said { digest: 0, peak: i64::MIN, trough: i64::MAX, low: i64::MAX, high: 0, trips: 0, joules: 0 };
    for t in 0..steps {
        part.homes(case, t);
        let mut load = 0;
        for l in 0..case.laterals {
            let (p, q) = part.total(l * case.depth, case.depth);
            lp[l] = p;
            lq[l] = q;
            load += p;
        }
        if matrix {
            grid::by_matrix(&case.shared, &r, &x, &part.p, &part.q, &mut part.volts);
        } else {
            grid::backbone(&case.shared, &lp, &lq, &mut heads);
            for l in 0..case.laterals {
                part.lateral(case, l * case.depth, heads[l]);
            }
        }
        part.mark();
        if load > said.peak {
            said.peak = load;
        }
        if load < said.trough {
            said.trough = load;
        }
        for v in part.volts.iter() {
            if *v < said.low {
                said.low = *v;
            }
            if *v > said.high {
                said.high = *v;
            }
        }
    }
    said.digest = part.close(FOLD_START);
    for h in 0..case.count() {
        said.trips += part.s[h * S + TRIPS];
        said.joules += part.s[h * S + JOULES];
    }
    said
}
