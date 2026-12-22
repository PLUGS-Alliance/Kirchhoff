//! Solves a large network of heat in tens of turns, where plain conjugate gradients take thousands.
//!
//! A plain turn passes heat on by one joint, so a board of hundreds of cells takes many turns until its far ends know of each other. Here
//! each turn also asks smaller and smaller copies of the network. In each copy, points that are joined well stand together as one, about four
//! at a time, down to a network that is small enough to be solved outright. What the copies say only steers the next step. The turns end by the
//! same rule as they did without them, and the temperatures still go through the proved check.

/// At most so many points are solved outright.
const SMALL: usize = 200;
/// At most so many points of one copy stand together in the next.
const MOST: u32 = 4;
/// A point goes together with another only if their joint has at least this part of its best joint's conductance.
const STRONG: f64 = 0.25;

/// A network, or a smaller copy of it.
struct Level {
    /// Where each point's joints begin, and for each the other end and its conductance. Joints to the air are not among them.
    first: Vec<usize>,
    ends: Vec<(u32, f64)>,
    /// What joins each point to the air, and all its conductance.
    ground: Vec<f64>,
    own: Vec<f64>,
    /// Which point of the next smaller copy each one belongs to.
    lump: Vec<u32>,
    /// What is asked of it, and its answer.
    feeds: Vec<f64>,
    x: Vec<f64>,
}

impl Level {
    fn new(first: Vec<usize>, ends: Vec<(u32, f64)>, mut ground: Vec<f64>) -> Level {
        let n = ground.len();
        let mut own = vec![0.0f64; n];
        for k in 0..n {
            let mut sum = 0.0;
            for (_, open) in &ends[first[k]..first[k + 1]] {
                sum += *open;
            }
            // A point that nothing joins to anything stays as it is.
            if sum + ground[k] <= 0.0 {
                ground[k] = 1.0;
            }
            own[k] = sum + ground[k];
        }
        Level { first, ends, ground, own, lump: Vec::new(), feeds: vec![0.0; n], x: vec![0.0; n] }
    }

    /// Puts each point together with the free one that it is joined to best, or if none is free with others that already stand together.
    /// `sizes` says how many points each one stands for already. Gives where each one goes, and how many points each place holds then.
    ///
    /// Without the second way, points whose neighbours are all taken stay alone, and the copies soon stop getting smaller.
    fn lumps(&self, sizes: &Vec<u32>) -> (Vec<u32>, Vec<u32>) {
        let n = self.own.len();
        let mut lump = vec![u32::MAX; n];
        let mut held: Vec<u32> = Vec::new();
        for k in 0..n {
            if lump[k] != u32::MAX {
                continue;
            }
            let ends = &self.ends[self.first[k]..self.first[k + 1]];
            let mut most = 0.0f64;
            for (_, open) in ends {
                most = if *open > most { *open } else { most };
            }
            let (mut free, mut free_open, mut taken, mut taken_open) = (k, 0.0f64, u32::MAX, 0.0f64);
            for (other, open) in ends {
                if *open < STRONG * most {
                    continue;
                }
                let (other, to) = (*other as usize, lump[*other as usize]);
                if to == u32::MAX {
                    if other != k && *open > free_open && sizes[k] + sizes[other] <= MOST {
                        (free, free_open) = (other, *open);
                    }
                } else if *open > taken_open && sizes[k] + held[to as usize] <= MOST {
                    (taken, taken_open) = (to, *open);
                }
            }
            if free != k {
                lump[k] = held.len() as u32;
                lump[free] = held.len() as u32;
                held.push(sizes[k] + sizes[free]);
            } else if taken != u32::MAX {
                lump[k] = taken;
                held[taken as usize] += sizes[k];
            } else {
                lump[k] = held.len() as u32;
                held.push(sizes[k]);
            }
        }
        (lump, held)
    }

    /// The copy in which the points that go to the same place are one.
    fn smaller(&self, lump: &Vec<u32>, count: usize) -> Level {
        let n = self.own.len();
        let mut from = vec![0usize; count + 1];
        for to in lump {
            from[*to as usize + 1] += 1;
        }
        for k in 0..count {
            from[k + 1] += from[k];
        }
        let mut next = from.clone();
        let mut members = vec![0usize; n];
        for k in 0..n {
            let to = lump[k] as usize;
            members[next[to]] = k;
            next[to] += 1;
        }
        let mut first = vec![0usize; count + 1];
        let mut ends: Vec<(u32, f64)> = Vec::new();
        let mut ground = vec![0.0f64; count];
        // Where the joint to each other point stands in the list, if it is this point's.
        let mut stands = vec![usize::MAX; count];
        for here in 0..count {
            let begin = ends.len();
            for member in &members[from[here]..from[here + 1]] {
                ground[here] += self.ground[*member];
                for (other, open) in &self.ends[self.first[*member]..self.first[*member + 1]] {
                    let to = lump[*other as usize] as usize;
                    if to == here {
                        continue;
                    }
                    if stands[to] != usize::MAX && stands[to] >= begin {
                        ends[stands[to]].1 += *open;
                    } else {
                        stands[to] = ends.len();
                        ends.push((to as u32, *open));
                    }
                }
            }
            first[here + 1] = ends.len();
        }
        Level::new(first, ends, ground)
    }

    /// Each point in turn takes the temperature that its neighbours ask for, up the list or down it.
    fn sweep(&mut self, down: bool) {
        let n = self.own.len();
        for turn in 0..n {
            let k = if down { n - 1 - turn } else { turn };
            let mut sum = self.feeds[k];
            for (other, open) in &self.ends[self.first[k]..self.first[k + 1]] {
                sum += *open * self.x[*other as usize];
            }
            self.x[k] = sum / self.own[k];
        }
    }

    /// What is still missing at a point.
    fn left(&self, k: usize) -> f64 {
        let mut sum = self.feeds[k] - self.own[k] * self.x[k];
        for (other, open) in &self.ends[self.first[k]..self.first[k + 1]] {
            sum += *open * self.x[*other as usize];
        }
        sum
    }
}

/// The smallest copy, solved outright: the lower half of its matrix, row by row, split into L D L'.
struct Outright {
    n: usize,
    rows: Vec<f64>,
}

impl Outright {
    fn new(level: &Level) -> Outright {
        let n = level.own.len();
        let mut rows = vec![0.0f64; n * n];
        for k in 0..n {
            rows[k * n + k] = level.own[k];
            for (other, open) in &level.ends[level.first[k]..level.first[k + 1]] {
                rows[k * n + *other as usize] -= *open;
            }
        }
        for j in 0..n {
            let turn = rows[j * n + j];
            for i in j + 1..n {
                let share = rows[i * n + j] / turn;
                if share != 0.0 {
                    for k in j + 1..i + 1 {
                        // Row k's entry in column j still holds L times D.
                        let there = if k == i { share * turn } else { rows[k * n + j] * turn };
                        rows[i * n + k] -= share * there;
                    }
                }
                rows[i * n + j] = share;
            }
        }
        Outright { n, rows }
    }

    fn solve(&self, level: &mut Level) {
        let n = self.n;
        for i in 0..n {
            let mut sum = level.feeds[i];
            for k in 0..i {
                sum -= self.rows[i * n + k] * level.x[k];
            }
            level.x[i] = sum;
        }
        for i in 0..n {
            level.x[i] /= self.rows[i * n + i];
        }
        for turn in 0..n {
            let i = n - 1 - turn;
            let x = level.x[i];
            for k in 0..i {
                level.x[k] -= self.rows[i * n + k] * x;
            }
        }
    }
}

/// A network with its smaller copies.
pub struct Coarse {
    levels: Vec<Level>,
    /// None if the copies stopped getting smaller too early. Then the last one is only smoothed.
    last: Option<Outright>,
}

impl Coarse {
    /// From each point's joints, without those to the air, and what joins it to the air.
    pub fn new(first: Vec<usize>, ends: Vec<(u32, f64)>, ground: Vec<f64>) -> Coarse {
        let mut levels = vec![Level::new(first, ends, ground)];
        loop {
            let depth = levels.len() - 1;
            let here = &levels[depth];
            let n = here.own.len();
            if n <= SMALL {
                break;
            }
            let (once, held) = here.lumps(&vec![1; n]);
            let half = here.smaller(&once, held.len());
            let (twice, held) = half.lumps(&held);
            if held.len() * 10 > n * 8 {
                break;
            }
            let next = half.smaller(&twice, held.len());
            let mut lump = Vec::with_capacity(n);
            for to in &once {
                lump.push(twice[*to as usize]);
            }
            levels[depth].lump = lump;
            levels.push(next);
        }
        let least = &levels[levels.len() - 1];
        let last = if least.own.len() <= SMALL { Some(Outright::new(least)) } else { None };
        Coarse { levels, last }
    }

    /// About what temperatures these feeds would give. The same feeds give the same, and twice the feeds twice as much.
    pub fn guess(&mut self, feeds: &Vec<f64>, out: &mut Vec<f64>) {
        self.levels[0].feeds.copy_from_slice(feeds);
        turn(&mut self.levels, &self.last);
        out.copy_from_slice(&self.levels[0].x);
    }
}

fn turn(levels: &mut [Level], last: &Option<Outright>) {
    let Some((here, rest)) = levels.split_first_mut() else {
        return;
    };
    if rest.len() == 0 {
        match last {
            Some(last) => last.solve(here),
            None => {
                here.x.fill(0.0);
                for _ in 0..10 {
                    here.sweep(false);
                    here.sweep(true);
                }
            }
        }
        return;
    }
    here.x.fill(0.0);
    here.sweep(false);
    rest[0].feeds.fill(0.0);
    for k in 0..here.own.len() {
        rest[0].feeds[here.lump[k] as usize] += here.left(k);
    }
    turn(rest, last);
    if rest.len() > 1 {
        // The next copy is itself only guessed at, so it is asked once more, for what its first answer left.
        let once = rest[0].x.clone();
        let mut missing = Vec::with_capacity(once.len());
        for k in 0..once.len() {
            missing.push(rest[0].left(k));
        }
        rest[0].feeds.copy_from_slice(&missing);
        turn(rest, last);
        for (x, once) in rest[0].x.iter_mut().zip(once.iter()) {
            *x += *once;
        }
    }
    for k in 0..here.own.len() {
        here.x[k] += rest[0].x[here.lump[k] as usize];
    }
    here.sweep(true);
}
