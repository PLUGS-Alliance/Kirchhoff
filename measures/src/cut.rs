//! How many nets run between two halves of the parts, and how that grows with the size of a block (Rent's rule).

use layout::Dice;

use crate::nets::NetList;
use crate::Reading;

/// How many random halves each search starts from.
pub const STARTS: usize = 20;
/// The fewest parts for which `rent` gives an answer, and the smallest block that it counts. The first was 32 until nine
/// designs of 35 to 45 parts gave exponents from -0.30 to 0.19, six of them below
/// the least that Lanzerotti, Fiorenza and Rand list, 0.12.
pub const RENT_PARTS: usize = 100;
pub const RENT_BLOCK: usize = 4;

struct Sides<'a> {
    touches: &'a Vec<Vec<usize>>,
    /// The parts being split, and the side of each.
    parts: &'a Vec<usize>,
    side: Vec<usize>,
    /// How many of the parts on each side touch each net.
    on: Vec<[usize; 2]>,
}

impl<'a> Sides<'a> {
    fn cut(&self) -> usize {
        let mut cut = 0;
        for on in &self.on {
            if on[0] > 0 && on[1] > 0 {
                cut += 1;
            }
        }
        cut
    }

    /// How many fewer nets are cut if this part goes over.
    fn gain(&self, i: usize) -> i64 {
        let side = self.side[i];
        let mut gain = 0;
        for net in &self.touches[self.parts[i]] {
            let on = self.on[*net];
            if on[1 - side] > 0 && on[side] == 1 {
                gain += 1;
            } else if on[1 - side] == 0 && on[side] > 1 {
                gain -= 1;
            }
        }
        gain
    }

    fn over(&mut self, i: usize) {
        let side = self.side[i];
        for net in &self.touches[self.parts[i]] {
            self.on[*net][side] -= 1;
            self.on[*net][1 - side] += 1;
        }
        self.side[i] = 1 - side;
    }

    /// One pass of Kernighan and Lin: swap the best pair, even at a loss, hold both, and at the end keep the best start
    /// of the row of swaps. The answer is how many fewer nets are cut.
    fn pass(&mut self) -> i64 {
        let count = self.parts.len();
        let mut held = Vec::new();
        for _ in 0..count {
            held.push(false);
        }
        let mut swaps: Vec<(usize, usize)> = Vec::new();
        let (mut sum, mut best, mut keep) = (0i64, 0i64, 0usize);
        while swaps.len() < count / 2 {
            let mut chosen: Option<(i64, usize, usize)> = None;
            let mut a = 0;
            while a < count {
                if !held[a] && self.side[a] == 0 {
                    let first = self.gain(a);
                    self.over(a);
                    let mut b = 0;
                    while b < count {
                        if !held[b] && self.side[b] == 1 && b != a {
                            let gain = first + self.gain(b);
                            let better = match chosen {
                                Some((most, _, _)) => gain > most,
                                None => true,
                            };
                            if better {
                                chosen = Some((gain, a, b));
                            }
                        }
                        b += 1;
                    }
                    self.over(a);
                }
                a += 1;
            }
            let Some((gain, a, b)) = chosen else {
                break;
            };
            self.over(a);
            self.over(b);
            held[a] = true;
            held[b] = true;
            swaps.push((a, b));
            sum += gain;
            if sum > best {
                best = sum;
                keep = swaps.len();
            }
        }
        while swaps.len() > keep {
            if let Some((a, b)) = swaps.pop() {
                self.over(a);
                self.over(b);
            }
        }
        best
    }
}

/// Splits these parts in two halves that differ by at most one part, with few nets cut. The answer is the side of each
/// part and the number of cut nets, so it is never less than the best split's.
pub fn split(touches: &Vec<Vec<usize>>, nets: usize, parts: &Vec<usize>, dice: &mut Dice) -> (Vec<usize>, usize) {
    let mut best: Option<(Vec<usize>, usize)> = None;
    let mut start = 0;
    while start < STARTS {
        let mut order: Vec<usize> = (0..parts.len()).collect();
        let mut left = order.len();
        while left > 1 {
            let other = dice.below(left);
            left -= 1;
            order.swap(left, other);
        }
        let mut sides = Sides { touches, parts, side: Vec::new(), on: Vec::new() };
        for _ in 0..nets {
            sides.on.push([0, 0]);
        }
        for _ in parts {
            sides.side.push(0);
        }
        let mut i = 0;
        while i < order.len() {
            let side = i % 2;
            sides.side[order[i]] = side;
            for net in &touches[parts[order[i]]] {
                sides.on[*net][side] += 1;
            }
            i += 1;
        }
        while sides.pass() > 0 {}
        let cut = sides.cut();
        let better = match &best {
            Some((_, least)) => cut < *least,
            None => true,
        };
        if better {
            best = Some((sides.side, cut));
        }
        start += 1;
    }
    match best {
        Some(best) => best,
        None => (Vec::new(), 0),
    }
}

/// The measure `cut`.
pub fn halves(list: &NetList, seed: u64) -> Reading {
    if list.parts.len() < 2 {
        return Reading::unknown("cut", "one part can't be split");
    }
    let mut dice = Dice::new(seed);
    let every: Vec<usize> = (0..list.parts.len()).collect();
    let (_, cut) = split(&list.touches(), list.nets.len(), &every, &mut dice);
    Reading {
        name: "cut",
        value: Some(cut as f64),
        low: None,
        high: Some(cut as f64),
        mark: "E",
        how: format!("the best of {} searches from random halves, seed {}: the true least is this or less", STARTS, seed),
    }
}

/// The measure `rent`: the slope of log(nets that leave a block) against log(parts in the block), over the blocks that
/// halving again and again makes.
pub fn rent(list: &NetList, seed: u64) -> Reading {
    let count = list.parts.len();
    if count < RENT_PARTS {
        return Reading::unknown("rent", &format!("{} parts make too few blocks. It takes {}", count, RENT_PARTS));
    }
    let touches = list.touches();
    let mut whole = Vec::new();
    for _ in &list.nets {
        whole.push(0usize);
    }
    for nets in &touches {
        for net in nets {
            whole[*net] += 1;
        }
    }
    let mut dice = Dice::new(seed);
    let mut todo: Vec<Vec<usize>> = Vec::new();
    todo.push((0..count).collect());
    let mut points: Vec<(f64, f64)> = Vec::new();
    while let Some(block) = todo.pop() {
        if block.len() < count {
            let mut inside = Vec::new();
            for _ in &list.nets {
                inside.push(0usize);
            }
            for part in &block {
                for net in &touches[*part] {
                    inside[*net] += 1;
                }
            }
            let mut leave = 0;
            let mut net = 0;
            while net < inside.len() {
                if inside[net] > 0 && inside[net] < whole[net] {
                    leave += 1;
                }
                net += 1;
            }
            if leave > 0 {
                points.push(((block.len() as f64).ln_nearest(), (leave as f64).ln_nearest()));
            }
        }
        if block.len() < 2 * RENT_BLOCK {
            continue;
        }
        let (side, _) = split(&touches, list.nets.len(), &block, &mut dice);
        let (mut one, mut two) = (Vec::new(), Vec::new());
        let mut i = 0;
        while i < block.len() {
            if side[i] == 0 {
                one.push(block[i]);
            } else {
                two.push(block[i]);
            }
            i += 1;
        }
        todo.push(one);
        todo.push(two);
    }
    let n = points.len() as f64;
    let (mut mean_x, mut mean_y) = (0.0, 0.0);
    for (x, y) in &points {
        mean_x += *x / n;
        mean_y += *y / n;
    }
    let (mut xx, mut xy) = (0.0, 0.0);
    for (x, y) in &points {
        xx += (*x - mean_x) * (*x - mean_x);
        xy += (*x - mean_x) * (*y - mean_y);
    }
    if points.len() < 6 || xx <= 0.0 {
        return Reading::unknown("rent", &format!("only {} blocks have nets that leave them", points.len()));
    }
    let slope = xy / xx;
    let mut left = 0.0;
    for (x, y) in &points {
        let off = *y - mean_y - slope * (*x - mean_x);
        left += off * off;
    }
    let error = (left / (n - 2.0) / xx).sqrt();
    Reading {
        name: "rent",
        value: Some(slope),
        low: Some(slope - 2.0 * error),
        high: Some(slope + 2.0 * error),
        mark: "E",
        how: format!("a line through {} blocks of {} to {} parts, seed {}; the range is two standard errors of the slope", points.len(), RENT_BLOCK, count.div_ceil(2), seed),
    }
}
