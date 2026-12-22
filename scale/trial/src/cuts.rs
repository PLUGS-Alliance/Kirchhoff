//! The ways to share one feeder, or many, among threads. Each gives the digest that one thread gives, or it is wrong.

use feeder::case::*;
use feeder::cut;
use feeder::grid;
use feeder::run::{whole, Part, Said};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;

/// In step: each thread holds some laterals, and all of them meet once a second to share the laterals' loads.
pub fn in_step(case: &Arc<Case>, feeder: usize, steps: i64, threads: usize) -> u64 {
    let each = case.laterals / threads;
    // Two seconds' loads: a thread may still read one second's while another writes the next.
    let mut cells = Vec::new();
    for _ in 0..4 * case.laterals {
        cells.push(AtomicI64::new(0));
    }
    let cells = Arc::new(cells);
    let gate = Arc::new(Barrier::new(threads));
    let mut handles = Vec::new();
    for w in 0..threads {
        let (case, cells, gate) = (case.clone(), cells.clone(), gate.clone());
        handles.push(thread::spawn(move || {
            let first = w * each;
            let mut part = Part::new(&case, feeder, first * case.depth, each * case.depth);
            let n = case.laterals;
            let (mut lp, mut lq, mut heads) = (vec![0; n], vec![0; n], vec![0; n]);
            for t in 0..steps {
                let side = (t % 2) as usize * 2 * n;
                part.homes(&case, t);
                for l in 0..each {
                    let (p, q) = part.total(l * case.depth, case.depth);
                    cells[side + 2 * (first + l)].store(p, Ordering::Relaxed);
                    cells[side + 2 * (first + l) + 1].store(q, Ordering::Relaxed);
                }
                gate.wait();
                for l in 0..n {
                    lp[l] = cells[side + 2 * l].load(Ordering::Relaxed);
                    lq[l] = cells[side + 2 * l + 1].load(Ordering::Relaxed);
                }
                grid::backbone(&case.shared, &lp, &lq, &mut heads);
                for l in 0..each {
                    part.lateral(&case, l * case.depth, heads[first + l]);
                }
                part.mark();
            }
            part
        }));
    }
    let mut digest = FOLD_START;
    for handle in handles {
        match handle.join() {
            Ok(part) => digest = part.close(digest),
            Err(never) => match never {},
        }
    }
    digest
}

/// What the windows cost beside their time.
#[derive(Clone)]
pub struct Trips {
    /// Rounds in all, the most in one window, and how many windows there were.
    pub rounds: i64,
    pub most: i64,
    pub windows: i64,
    /// Laterals run over all rounds, against laterals times windows if every guess were right.
    pub runs: i64,
    /// Bytes that would cross between machines: each guess sent and each answer, 8 bytes a number.
    pub bytes: i64,
}

/// By windows: each lateral runs `width` seconds alone on a guess of what the others drop at its head, until no guess
/// changes.
pub fn by_windows(case: &Arc<Case>, feeder: usize, steps: i64, threads: usize, width: i64) -> (u64, Trips) {
    let n = case.laterals;
    let mut trips = Trips { rounds: 0, most: 0, windows: 0, runs: 0, bytes: 0 };
    let mut parts = Vec::new();
    for l in 0..n {
        parts.push(Part::new(case, feeder, l * case.depth, case.depth));
    }
    let mut last = vec![0; n];
    let mut from = 0;
    while from < steps {
        let seconds = (if steps - from < width { steps - from } else { width }) as usize;
        let mut guess = Vec::new();
        for l in 0..n {
            guess.push(vec![last[l]; seconds]);
        }
        let mut done = parts.clone();
        let (mut ps, mut qs) = (vec![Vec::new(); n], vec![Vec::new(); n]);
        let mut stale = Vec::new();
        for l in 0..n {
            stale.push(l);
        }
        let mut rounds = 0;
        while !stale.is_empty() {
            rounds += 1;
            trips.runs += stale.len() as i64;
            trips.bytes += (stale.len() * seconds * 24) as i64;
            let mut handles = Vec::new();
            for w in 0..threads {
                let mut mine = Vec::new();
                let mut k = w;
                while k < stale.len() {
                    let l = stale[k];
                    mine.push((l, parts[l].clone(), guess[l].clone()));
                    k += threads;
                }
                let case = case.clone();
                handles.push(thread::spawn(move || {
                    let mut out = Vec::new();
                    for (l, start, guess) in mine {
                        let mut part = start;
                        let (p, q) = cut::window(&case, &mut part, l, from, &guess);
                        out.push((l, part, p, q));
                    }
                    out
                }));
            }
            for handle in handles {
                match handle.join() {
                    Ok(out) => {
                        for (l, part, p, q) in out {
                            done[l] = part;
                            ps[l] = p;
                            qs[l] = q;
                        }
                    }
                    Err(never) => match never {},
                }
            }
            stale = Vec::new();
            for l in 0..n {
                let better = cut::others(case, l, &ps, &qs, seconds);
                if better != guess[l] {
                    guess[l] = better;
                    stale.push(l);
                }
            }
        }
        for l in 0..n {
            last[l] = guess[l][seconds - 1];
        }
        parts = done;
        trips.rounds += rounds;
        trips.windows += 1;
        if rounds > trips.most {
            trips.most = rounds;
        }
        from += width;
    }
    let mut digest = FOLD_START;
    for part in parts.iter() {
        digest = part.close(digest);
    }
    (digest, trips)
}

/// Whole feeders, each on one thread: the cut the design uses.
pub fn many(case: &Arc<Case>, steps: i64, threads: usize) -> Vec<Said> {
    let mut handles = Vec::new();
    for w in 0..threads {
        let case = case.clone();
        handles.push(thread::spawn(move || {
            let mut out = Vec::new();
            let mut f = w;
            while f < case.feeders {
                out.push((f, whole(&case, f, steps, false)));
                f += threads;
            }
            out
        }));
    }
    let mut found = Vec::new();
    for _ in 0..case.feeders {
        found.push(None);
    }
    for handle in handles {
        match handle.join() {
            Ok(out) => {
                for (f, said) in out {
                    found[f] = Some(said);
                }
            }
            Err(never) => match never {},
        }
    }
    let mut all = Vec::new();
    for x in found {
        if let Some(said) = x {
            all.push(said);
        }
    }
    all
}
