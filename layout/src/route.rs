//! Finds ways for the copper on two faces, on a grid.
//!
//! A net is routed while the others are in place. It can't cross their pads, and it can cross their copper at a price.
//! Whoever is crossed is taken up and routed again later, and each time the price of crossing it goes up.

use crate::Dice;
use crate::{larger, smaller};
use board::{edge, see_through, spacing, Kind};
use std::simd::prelude::*;

/// The grid, in nanometres.
pub const GRID: i64 = 200_000;
/// The price of one step.
const STEP: u32 = 10;
/// The price of a hole from face to face.
const HOLE: u32 = 250;
/// The price of a corner.
const CORNER: u32 = 4;
/// A hole's copper and its drill, in nanometres.
pub const VIA: i64 = 600_000;
pub const DRILL: i64 = 300_000;

/// A box in nanometres on one face or on both.
#[derive(Clone, Copy)]
pub struct Shape {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub front: bool,
    pub back: bool,
}

#[derive(Clone)]
pub struct Net {
    pub kind: Kind,
    pub stand: usize,
    /// How wide its copper is.
    pub width: i64,
    /// Whether its current decides its width. Then it stays on one face and passes through no pad.
    pub heavy: bool,
    pub pads: Vec<Shape>,
    /// The box that each pad surely fills. A round pad's is smaller than the pad.
    pub inner: Vec<Shape>,
}

#[derive(Clone)]
pub enum Piece {
    Plate(Shape),
    Track { x0: i64, y0: i64, x1: i64, y1: i64, width: i64, back: bool },
    Via { x: i64, y: i64 },
}

pub struct Task {
    pub width: i64,
    pub height: i64,
    pub nets: Vec<Net>,
    /// Where no copper may lie but a part's own pads, on the front.
    pub quiet: Vec<Shape>,
    /// How many times a net may be routed, over all.
    pub tries: usize,
    /// How many orders of the wide nets to try, until one settles.
    pub turns: u64,
}

pub struct Routed {
    pub copper: Vec<Vec<Piece>>,
    /// The nets that found no way, and how many of their pads are left.
    pub open: Vec<(usize, usize)>,
    pub tries: usize,
    /// How many nets were still in the line, after each thousand tries.
    pub line: Vec<usize>,
    /// How many tries the wide nets took by themselves.
    pub wide: usize,
}

impl Routed {
    /// The joints that are still open.
    pub fn left(&self) -> usize {
        let mut sum = 0;
        for (_, pads) in &self.open {
            sum += *pads;
        }
        sum
    }
}

struct Grid {
    across: usize,
    down: usize,
}

impl Grid {
    fn cells(&self) -> usize {
        self.across * self.down
    }
}

/// Marks every cell whose middle is nearer to a box than `reach`.
fn paint(grid: &Grid, map: &mut Vec<u32>, shape: &Shape, reach: i64, price: u32) {
    rows(grid, shape, reach, |from, to| raise(&mut map[from..to], price));
}

/// The cells whose middle is nearer to a box than `reach`, a row at a time.
fn rows(grid: &Grid, shape: &Shape, reach: i64, mut each: impl FnMut(usize, usize)) {
    if reach <= 0 {
        return;
    }
    let first = larger(0.0, ((shape.y0 - reach) / GRID) as f64 - 1.0) as i64;
    let mut row = first;
    while row < grid.down as i64 {
        let y = row * GRID;
        if y >= shape.y1 + reach {
            return;
        }
        let off = if y < shape.y0 { shape.y0 - y } else if y > shape.y1 { y - shape.y1 } else { 0 };
        if off < reach {
            let side = ((reach as f64) * (reach as f64) - (off as f64) * (off as f64)).sqrt();
            let (from, to) = (shape.x0 as f64 - side, shape.x1 as f64 + side);
            // Only cells that are nearer than that count, and those on the line don't.
            let mut x = larger(0.0, (from / GRID as f64).floor() - 1.0) as i64;
            while ((x * GRID) as f64) <= from + 1.0 {
                x += 1;
            }
            let mut end = larger(0.0, (to / GRID as f64).ceil()) as i64;
            while end > x && ((end - 1) * GRID) as f64 >= to - 1.0 {
                end -= 1;
            }
            while ((end * GRID) as f64) < to - 1.0 {
                end += 1;
            }
            end = if end > grid.across as i64 { grid.across as i64 } else { end };
            if x < end {
                let begin = row as usize * grid.across;
                each(begin + x as usize, begin + end as usize);
            }
        }
        row += 1;
    }
}

/// Lets no cell of these cost less than a price.
fn raise(cells: &mut [u32], price: u32) {
    let least = Simd::<u32, 8>::splat(price);
    let (eights, rest) = cells.as_chunks_mut::<8>();
    for eight in eights {
        *eight = Simd::<u32, 8>::from_array(*eight).simd_max(least).to_array();
    }
    for cell in rest {
        *cell = if *cell < price { price } else { *cell };
    }
}

/// No other price comes near it.
const WALL: u32 = 1_000_000;

/// Where one net may never go, whatever way the others take: near their pads, at the board's edge and in the quiet places. A bit for each cell,
/// for its tracks on each face, and for a hole.
struct Walls {
    front: Vec<u8>,
    back: Vec<u8>,
    hole: Vec<u8>,
}

impl Walls {
    fn new(task: &Task, grid: &Grid, n: usize) -> Walls {
        let net = &task.nets[n];
        let cells = grid.cells();
        let mut prices = Prices { front: zeros(cells), back: zeros(cells), hole: zeros(cells) };
        let mut m = 0;
        while m < task.nets.len() {
            if m != n {
                let other = &task.nets[m];
                let (off, through) = (least(net, other), see_through(net.kind, other.kind));
                for pad in &other.pads {
                    bar(&mut prices, grid, net, pad, off, through, WALL);
                }
            }
            m += 1;
        }
        for shape in &task.quiet {
            let mut mine = false;
            for pad in &net.pads {
                mine = mine || (pad.x0 >= shape.x0 && pad.x1 <= shape.x1 && pad.y0 >= shape.y0 && pad.y1 <= shape.y1);
            }
            if !mine {
                bar(&mut prices, grid, net, shape, 1, false, WALL);
            }
        }
        let off = edge(net.kind) as i64;
        for (x0, y0, x1, y1) in [
            (-GRID, -GRID, 0, task.height + GRID), (-GRID, -GRID, task.width + GRID, 0),
            (task.width, -GRID, task.width + GRID, task.height + GRID), (-GRID, task.height, task.width + GRID, task.height + GRID),
        ] {
            bar(&mut prices, grid, net, &Shape { x0, y0, x1, y1, front: true, back: true }, off, true, WALL);
        }
        let bits = |map: &Vec<u32>| {
            let mut all = Vec::with_capacity(cells / 8 + 1);
            for eight in map.chunks(8) {
                let mut bits = 0;
                for (k, price) in eight.iter().enumerate() {
                    bits |= ((*price >= WALL) as u8) << k;
                }
                all.push(bits);
            }
            all
        };
        Walls { front: bits(&prices.front), back: bits(&prices.back), hole: bits(&prices.hole) }
    }
}

/// Starts a map of prices with the walls, and with what is known already for the other cells.
fn start(map: &mut Vec<u32>, known: &[u32], walls: &Vec<u8>) {
    let wall = Simd::<u32, 8>::splat(WALL);
    let (eights, rest) = map.as_mut_slice().as_chunks_mut::<8>();
    let (olds, ends) = known.as_chunks::<8>();
    let whole = eights.len();
    for ((eight, old), bits) in eights.iter_mut().zip(olds.iter()).zip(walls.iter()) {
        *eight = Mask::<i32, 8>::from_bitmask(*bits as u64).select(wall, Simd::<u32, 8>::from_array(*old)).to_array();
    }
    for (k, (cell, old)) in rest.iter_mut().zip(ends.iter()).enumerate() {
        *cell = if walls[whole] >> k & 1 != 0 { WALL } else { *old };
    }
}

/// The price of each cell for one net: for its tracks on each face, and for a hole.
struct Prices {
    front: Vec<u32>,
    back: Vec<u32>,
    hole: Vec<u32>,
}

fn zeros(count: usize) -> Vec<u32> {
    let mut all = Vec::with_capacity(count);
    let mut k = 0;
    while k < count {
        all.push(0);
        k += 1;
    }
    all
}

fn grown(shape: &Shape, by: i64) -> Shape {
    Shape { x0: shape.x0 - by, y0: shape.y0 - by, x1: shape.x1 + by, y1: shape.y1 + by, ..*shape }
}

/// The distance that two nets keep.
fn least(a: &Net, b: &Net) -> i64 {
    spacing(a.stand != 0 && a.stand == b.stand, a.kind, b.kind) as i64
}

/// All that decides which cells a net's copper bars for another one: whether that one is wide and half its width, the distance that the two
/// keep, and whether the board's two faces count as one.
#[derive(Clone, Copy, PartialEq)]
struct Asks {
    heavy: bool,
    half: i64,
    off: i64,
    through: bool,
}

/// The cells that a way bars for the nets that ask alike: for their tracks on each face, and for their holes. From where to where, in order,
/// and none of them twice.
struct Barred {
    asks: Asks,
    front: Vec<(u32, u32)>,
    back: Vec<(u32, u32)>,
    hole: Vec<(u32, u32)>,
}

impl Barred {
    fn new(grid: &Grid, shapes: &Vec<Shape>, asks: Asks) -> Barred {
        let (mut front, mut back, mut hole) = (Vec::new(), Vec::new(), Vec::new());
        for shape in shapes {
            let (shape_of, reach) = if asks.heavy { (grown(shape, asks.half), asks.off) } else { (*shape, asks.off + asks.half) };
            let (on_front, on_back) = (shape.front || asks.through, shape.back || asks.through);
            rows(grid, &shape_of, reach, |from, to| {
                if on_front {
                    front.push((from as u32, to as u32));
                }
                if on_back {
                    back.push((from as u32, to as u32));
                }
            });
            if !asks.heavy {
                rows(grid, shape, asks.off + VIA / 2, |from, to| hole.push((from as u32, to as u32)));
            }
        }
        Barred { asks, front: joined(front), back: joined(back), hole: joined(hole) }
    }
}

/// The same cells, in order and none of them twice.
fn joined(mut all: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    all.sort_by(|a, b| a.0.cmp(&b.0));
    let mut joined: Vec<(u32, u32)> = Vec::with_capacity(all.len());
    for (from, to) in all {
        match joined.last_mut() {
            Some(last) if from <= last.1 => last.1 = if to > last.1 { to } else { last.1 },
            _ => joined.push((from, to)),
        }
    }
    joined
}

fn bar(prices: &mut Prices, grid: &Grid, net: &Net, shape: &Shape, off: i64, through: bool, price: u32) {
    let half = net.width / 2;
    // A wide net is made of plates with square ends, and the others of tracks with round ones.
    let (shape_of, reach) = if net.heavy { (grown(shape, half), off) } else { (*shape, off + half) };
    if shape.front || through {
        paint(grid, &mut prices.front, &shape_of, reach, price);
    }
    if shape.back || through {
        paint(grid, &mut prices.back, &shape_of, reach, price);
    }
    if !net.heavy {
        paint(grid, &mut prices.hole, shape, off + VIA / 2, price);
    }
}

/// The boxes that a piece of copper fills. A track's round ends are taken as square.
fn boxes(piece: &Piece) -> Shape {
    match piece {
        Piece::Plate(shape) => *shape,
        Piece::Track { x0, y0, x1, y1, width, back } => {
            let half = width / 2;
            let (a, b) = if x0 < x1 { (*x0, *x1) } else { (*x1, *x0) };
            let (c, d) = if y0 < y1 { (*y0, *y1) } else { (*y1, *y0) };
            Shape { x0: a - half, y0: c - half, x1: b + half, y1: d + half, front: !*back, back: *back }
        }
        Piece::Via { x, y } => {
            let half = VIA / 2;
            Shape { x0: x - half, y0: y - half, x1: x + half, y1: y + half, front: true, back: true }
        }
    }
}

/// Whether two pieces on different nets are nearer than they may be.
fn close(a: &Shape, b: &Shape, off: i64, through: bool) -> bool {
    if !through && !((a.front && b.front) || (a.back && b.back)) {
        return false;
    }
    let across = if b.x0 > a.x1 { b.x0 - a.x1 } else if a.x0 > b.x1 { a.x0 - b.x1 } else { 0 };
    let along = if b.y0 > a.y1 { b.y0 - a.y1 } else if a.y0 > b.y1 { a.y0 - b.y1 } else { 0 };
    if across >= off || along >= off {
        return false;
    }
    (across as f64) * (across as f64) + (along as f64) * (along as f64) < (off as f64) * (off as f64) - 1.0
}

/// The cells inside a pad from which a net can start.
fn inside(grid: &Grid, net: &Net, pad: &Shape) -> Vec<(usize, bool)> {
    let axis = |a: i64, b: i64, most: usize| {
        let middle = (a + b) / 2;
        let mut found: Vec<usize> = Vec::new();
        // All of the copper's width goes into the pad if it fits. A thin track can start anywhere in it.
        let off = if net.heavy { net.width / 2 } else { smaller((net.width / 2) as f64, ((b - a) / 2) as f64) as i64 };
        let mut k = (a / GRID) as usize;
        while (k as i64) * GRID <= b {
            let at = k as i64 * GRID;
            if at >= a + off && at <= b - off && k < most {
                found.push(k);
            }
            k += 1;
        }
        if found.len() == 0 {
            found.push(((middle + GRID / 2) / GRID) as usize);
        }
        found
    };
    let (xs, ys) = (axis(pad.x0, pad.x1, grid.across), axis(pad.y0, pad.y1, grid.down));
    let mut all = Vec::new();
    for y in &ys {
        for x in &xs {
            let cell = y * grid.across + x;
            if pad.front {
                all.push((cell, false));
            }
            if pad.back {
                all.push((cell, true));
            }
        }
    }
    all
}

/// The cheapest way from some cells to others. A place in the search is a cell, a face and the direction it was entered.
struct Search {
    /// The price so far of each place, and the round that wrote it.
    cost: Vec<u32>,
    round: Vec<u32>,
    from: Vec<u8>,
    now: u32,
    /// The round in which each place was last a goal.
    goal: Vec<u32>,
    buckets: Vec<Vec<(u32, u32)>>,
    /// The least and the most that went into a bucket since they were last emptied.
    low: u32,
    high: u32,
}

const SPAN: usize = 1 << 15;

impl Search {
    fn new(cells: usize) -> Search {
        let mut from: Vec<u8> = Vec::with_capacity(2 * cells);
        let mut k = 0;
        while k < 2 * cells {
            from.push(0);
            k += 1;
        }
        let mut buckets = Vec::new();
        k = 0;
        while k < SPAN {
            buckets.push(Vec::new());
            k += 1;
        }
        Search { cost: zeros(2 * cells), round: zeros(2 * cells), from, now: 0, goal: zeros(2 * cells), buckets, low: u32::MAX, high: 0 }
    }

    /// The way from a start to a goal, as places from goal to start, or `None`.
    fn find(
        &mut self,
        grid: &Grid,
        prices: &Prices,
        holes: bool,
        starts: &Vec<(usize, bool)>,
        goals: &Vec<(usize, bool)>,
    ) -> Option<Vec<(usize, bool)>> {
        let cells = grid.cells();
        if goals.len() == 0 {
            return None;
        }
        self.now += 1;
        if self.low <= self.high {
            if (self.high - self.low) as usize >= SPAN {
                for bucket in &mut self.buckets {
                    bucket.clear();
                }
            } else {
                for total in self.low..self.high + 1 {
                    self.buckets[total as usize % SPAN].clear();
                }
            }
        }
        (self.low, self.high) = (u32::MAX, 0);
        // The guess of what is left is the way along the grid to the box round the goals.
        let (mut gx0, mut gx1, mut gy0, mut gy1) = (usize::MAX, 0, usize::MAX, 0);
        for (cell, _) in goals {
            let (x, y) = (cell % grid.across, cell / grid.across);
            gx0 = if x < gx0 { x } else { gx0 };
            gx1 = if x > gx1 { x } else { gx1 };
            gy0 = if y < gy0 { y } else { gy0 };
            gy1 = if y > gy1 { y } else { gy1 };
        }
        let left = |cell: usize| -> u32 {
            let (x, y) = (cell % grid.across, cell / grid.across);
            let dx = if x < gx0 { gx0 - x } else if x > gx1 { x - gx1 } else { 0 };
            let dy = if y < gy0 { gy0 - y } else if y > gy1 { y - gy1 } else { 0 };
            (dx + dy) as u32 * STEP
        };
        let price = |cell: usize, back: bool| if back { prices.back[cell] } else { prices.front[cell] };
        let mut waiting = 0;
        let mut at = u32::MAX;
        for (cell, back) in starts {
            let extra = price(*cell, *back);
            if extra >= WALL {
                continue;
            }
            let place = *cell + if *back { cells } else { 0 };
            self.cost[place] = extra;
            self.round[place] = self.now;
            self.from[place] = 0;
            let total = extra + left(*cell);
            self.buckets[total as usize % SPAN].push((place as u32, extra));
            self.low = if total < self.low { total } else { self.low };
            self.high = if total > self.high { total } else { self.high };
            at = if total < at { total } else { at };
            waiting += 1;
        }
        if waiting == 0 {
            return None;
        }
        for (cell, back) in goals {
            if price(*cell, *back) < WALL {
                self.goal[*cell + if *back { cells } else { 0 }] = self.now;
            }
        }
        while waiting > 0 {
            let Some((place, known)) = self.buckets[at as usize % SPAN].pop() else {
                at += 1;
                continue;
            };
            waiting -= 1;
            let place = place as usize;
            if self.cost[place] != known || self.round[place] != self.now {
                continue;
            }
            if self.goal[place] == self.now {
                return Some(self.trace(grid, place));
            }
            let (cell, back) = if place >= cells { (place - cells, true) } else { (place, false) };
            let (x, y) = (cell % grid.across, cell / grid.across);
            let came = self.from[place];
            let mut way = 1;
            while way <= 5 {
                let (next, turned) = match way {
                    1 if x + 1 < grid.across => (place + 1, false),
                    2 if x > 0 => (place - 1, false),
                    3 if y + 1 < grid.down => (place + grid.across, false),
                    4 if y > 0 => (place - grid.across, false),
                    5 if holes => (if back { place - cells } else { place + cells }, true),
                    _ => {
                        way += 1;
                        continue;
                    }
                };
                let there = next % cells;
                let there_back = next >= cells;
                let mut extra = price(there, there_back);
                if turned {
                    let hole = prices.hole[cell];
                    extra = if hole > extra { hole } else { extra };
                }
                if extra < WALL {
                    let step = if turned { HOLE } else { STEP };
                    let corner = if came != 0 && came != way && came != 5 && !turned { CORNER } else { 0 };
                    let cost = known + step + corner + extra;
                    if self.round[next] != self.now || cost < self.cost[next] {
                        self.cost[next] = cost;
                        self.round[next] = self.now;
                        self.from[next] = way;
                        let total = cost + left(there);
                        self.buckets[total as usize % SPAN].push((next as u32, cost));
                        self.low = if total < self.low { total } else { self.low };
                        self.high = if total > self.high { total } else { self.high };
                        waiting += 1;
                    }
                }
                way += 1;
            }
        }
        None
    }

    fn trace(&self, grid: &Grid, goal: usize) -> Vec<(usize, bool)> {
        let cells = grid.cells();
        let mut way = Vec::new();
        let mut place = goal;
        loop {
            way.push((place % cells, place >= cells));
            place = match self.from[place] {
                1 => place - 1,
                2 => place + 1,
                3 => place - grid.across,
                4 => place + grid.across,
                5 => if place >= cells { place - cells } else { place + cells },
                _ => return way,
            };
        }
    }
}

/// A way on the grid as pieces of copper.
fn pieces(grid: &Grid, net: &Net, way: &Vec<(usize, bool)>, out: &mut Vec<Piece>) {
    let point = |cell: usize| ((cell % grid.across) as i64 * GRID, (cell / grid.across) as i64 * GRID);
    if !net.heavy {
        // Two tracks that meet end to end share no area but their round ends. So a square inside the end joins them.
        for (cell, back) in [way[0], way[way.len() - 1]] {
            let ((x, y), half) = (point(cell), net.width * 7 / 20);
            out.push(Piece::Plate(Shape { x0: x - half, y0: y - half, x1: x + half, y1: y + half, front: !back, back }));
        }
    }
    let mut k = 0;
    while k + 1 < way.len() {
        let ((a, back), (b, other)) = (way[k], way[k + 1]);
        if back != other {
            let (x, y) = point(a);
            out.push(Piece::Via { x, y });
            k += 1;
            continue;
        }
        let (x0, y0) = point(a);
        let (mut x1, mut y1) = point(b);
        let (dx, dy) = (x1 - x0, y1 - y0);
        k += 1;
        while k + 1 < way.len() && way[k + 1].1 == back {
            let (x, y) = point(way[k + 1].0);
            if x - x1 != dx || y - y1 != dy {
                break;
            }
            x1 = x;
            y1 = y;
            k += 1;
        }
        let track = Piece::Track { x0, y0, x1, y1, width: net.width, back };
        if net.heavy {
            out.push(Piece::Plate(boxes(&track)));
        } else {
            out.push(track);
        }
    }
}

/// Where a wide net meets a pad, one plate covers both. So all that comes to a pad meets in copper as wide as it needs.
fn cover(grid: &Grid, net: &Net, pad: &Shape, at: (usize, bool)) -> Shape {
    let (x, y) = ((at.0 % grid.across) as i64 * GRID, (at.0 / grid.across) as i64 * GRID);
    let half = net.width / 2;
    let plate = Shape { x0: x - half, y0: y - half, x1: x + half, y1: y + half, front: !at.1, back: at.1 };
    Shape {
        x0: if pad.x0 < plate.x0 { pad.x0 } else { plate.x0 },
        y0: if pad.y0 < plate.y0 { pad.y0 } else { plate.y0 },
        x1: if pad.x1 > plate.x1 { pad.x1 } else { plate.x1 },
        y1: if pad.y1 > plate.y1 { pad.y1 } else { plate.y1 },
        ..plate
    }
}

/// Whether a plate of one net is too close to a pad of another.
fn blocked(task: &Task, n: usize, plate: &Shape) -> bool {
    let mut m = 0;
    while m < task.nets.len() {
        if m != n {
            let (a, b) = (&task.nets[n], &task.nets[m]);
            for pad in &b.pads {
                if close(plate, pad, least(a, b), see_through(a.kind, b.kind)) {
                    return true;
                }
            }
        }
        m += 1;
    }
    false
}

/// One way that was found, as cells and as copper.
struct Way {
    cells: Vec<(usize, bool)>,
    pieces: Vec<Piece>,
    shapes: Vec<Shape>,
    /// What it bars, for each kind of net that has asked so far.
    barred: Vec<Barred>,
}

/// Which pads and ways of a net hang together. Each has a number, and the same one if they do.
fn together(grid: &Grid, landing: &Vec<Vec<(usize, bool)>>, ways: &Vec<Way>, mark: &mut Vec<u32>) -> Vec<usize> {
    let cells = grid.cells();
    let pads = landing.len();
    let mut lead: Vec<usize> = Vec::new();
    let mut k = 0;
    while k < pads + ways.len() {
        lead.push(k);
        k += 1;
    }
    fn join(lead: &mut Vec<usize>, a: usize, b: usize) {
        let (a, b) = (lead[a], lead[b]);
        if a == b {
            return;
        }
        let (to, from) = if a < b { (a, b) } else { (b, a) };
        let mut k = 0;
        while k < lead.len() {
            if lead[k] == from {
                lead[k] = to;
            }
            k += 1;
        }
    }
    k = 0;
    while k < ways.len() {
        for (cell, back) in &ways[k].cells {
            let place = *cell + if *back { cells } else { 0 };
            if mark[place] == 0 {
                mark[place] = k as u32 + 1;
            } else {
                join(&mut lead, pads + k, pads + mark[place] as usize - 1);
            }
        }
        k += 1;
    }
    k = 0;
    while k < pads {
        for (cell, back) in &landing[k] {
            let way = mark[*cell + if *back { cells } else { 0 }];
            if way != 0 {
                join(&mut lead, k, pads + way as usize - 1);
            }
        }
        k += 1;
    }
    for way in ways {
        for (cell, back) in &way.cells {
            mark[*cell + if *back { cells } else { 0 }] = 0;
        }
    }
    lead
}

/// Routes every net, the wide ones among themselves first.
pub fn route(task: &Task) -> Routed {
    let mut best = attempt(task, 0);
    let mut turn = 1;
    // A board whose wide nets don't settle in three orders isn't worth more.
    let mut settled = best.wide < best.tries;
    while turn < task.turns && best.left() > 0 && (settled || turn < 3) {
        let next = attempt(task, turn);
        settled = settled || next.wide < next.tries;
        if next.left() < best.left() {
            best = next;
        }
        turn += 1;
    }
    best
}

/// One go at the board. Each turn takes the wide nets in another order.
fn attempt(task: &Task, turn: u64) -> Routed {
    let mut dice = Dice::new(turn + 1);
    let grid = Grid { across: (task.width / GRID + 1) as usize, down: (task.height / GRID + 1) as usize };
    let cells = grid.cells();
    let mut search = Search::new(cells);
    let mut mark = zeros(2 * cells);
    let mut past = zeros(2 * cells);
    let nothing = zeros(cells);
    let mut prices = Prices { front: zeros(cells), back: zeros(cells), hole: zeros(cells) };
    let mut walls: Vec<Option<Walls>> = Vec::new();
    let mut ways: Vec<Vec<Way>> = Vec::new();
    let mut landing: Vec<Vec<Vec<(usize, bool)>>> = Vec::new();
    let mut ripped: Vec<u32> = Vec::new();
    let mut left: Vec<usize> = Vec::new();
    let mut waits: Vec<bool> = Vec::new();
    let mut line: Vec<(f64, usize)> = Vec::new();
    let mut n = 0;
    for net in &task.nets {
        ways.push(Vec::new());
        ripped.push(0);
        walls.push(None);
        left.push(0);
        waits.push(net.pads.len() > 1);
        let mut mine = Vec::new();
        let mut through = true;
        for pad in &net.pads {
            through = through && pad.back;
        }
        let mut p = 0;
        for pad in &net.pads {
            let mut cells = inside(&grid, net, if net.heavy { pad } else { &net.inner[p] });
            p += 1;
            if net.heavy {
                // A wide net changes faces only in a pad that is as wide as it has to be. Otherwise it stays on one: on the
                // back if every pad goes through. And the plate that covers the pad has to keep its distance too.
                let room = &net.inner[p - 1];
                let bears = room.x1 - room.x0 >= net.width && room.y1 - room.y0 >= net.width;
                let mut k = 0;
                while k < cells.len() {
                    if (!bears && cells[k].1 != through) || blocked(task, n, &cover(&grid, net, pad, cells[k])) {
                        let _ = cells.remove(k);
                    } else {
                        k += 1;
                    }
                }
            }
            mine.push(cells);
        }
        landing.push(mine);
        if net.pads.len() > 1 {
            let mut whole = net.pads[0];
            for pad in &net.pads {
                whole.x0 = if pad.x0 < whole.x0 { pad.x0 } else { whole.x0 };
                whole.y0 = if pad.y0 < whole.y0 { pad.y0 } else { whole.y0 };
                whole.x1 = if pad.x1 > whole.x1 { pad.x1 } else { whole.x1 };
                whole.y1 = if pad.y1 > whole.y1 { pad.y1 } else { whole.y1 };
            }
            let long = (whole.x1 - whole.x0 + whole.y1 - whole.y0) as f64;
            let weight = if turn == 0 { -1.0e12 * net.width as f64 } else { -1.0e12 * dice.share() };
            let shake = if turn == 0 { 1.0 } else { 0.4 + 1.2 * dice.share() };
            line.push((if net.heavy { weight + long } else { long * shake }, n));
        }
        n += 1;
    }
    line.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut queue, mut later): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    for (_, n) in &line {
        if task.nets[*n].heavy { queue.push(*n) } else { later.push(*n) }
    }
    let wide = queue.len();
    let (mut first, mut tries) = (0, 0);
    let mut settled = 0;
    let mut circling = 0;
    let mut waiting = Vec::new();
    while tries < task.tries {
        // Two nets that take turns will never agree, and a board whose wide nets don't settle has no use.
        if queue.len() - first <= 2 {
            circling += 1;
        } else {
            circling = 0;
        }
        if circling > 1500 || (settled == 0 && tries > 300) {
            break;
        }
        if first == queue.len() {
            if settled != 0 || later.len() == 0 {
                break;
            }
            settled = tries;
            for n in &later {
                queue.push(*n);
            }
        }
        let n = queue[first];
        first += 1;
        tries += 1;
        waits[n] = false;
        if tries % 1000 == 0 {
            waiting.push(queue.len() - first);
        }
        let net = &task.nets[n];
        // What this net may not cross, and what it may at a price.
        if walls[n].is_none() {
            walls[n] = Some(Walls::new(task, &grid, n));
        }
        if let Some(walls) = &walls[n] {
            start(&mut prices.front, &past[..cells], &walls.front);
            start(&mut prices.back, &past[cells..], &walls.back);
            start(&mut prices.hole, &nothing, &walls.hole);
        }
        let mut m = 0;
        while m < task.nets.len() {
            if m != n {
                let other = &task.nets[m];
                let off = least(net, other);
                let through = see_through(net.kind, other.kind);
                let often = if ripped[m] < 200 { ripped[m] } else { 200 };
                let price = if other.heavy && net.heavy { 100 } else if other.heavy { 400 + 20 * often } else { 60 + 20 * often };
                let asks = Asks { heavy: net.heavy, half: net.width / 2, off, through };
                for way in &mut ways[m] {
                    let known = match way.barred.iter().position(|barred| barred.asks == asks) {
                        Some(known) => known,
                        None => {
                            let barred = Barred::new(&grid, &way.shapes, asks);
                            way.barred.push(barred);
                            way.barred.len() - 1
                        }
                    };
                    let barred = &way.barred[known];
                    for (map, cells) in [(&mut prices.front, &barred.front), (&mut prices.back, &barred.back), (&mut prices.hole, &barred.hole)] {
                        for (from, to) in cells {
                            raise(&mut map[*from as usize..*to as usize], price);
                        }
                    }
                }
            }
            m += 1;
        }
        // Joins one lot of pads to the others until they all hang together.
        let pads = net.pads.len();
        let mut stuck: Vec<usize> = Vec::new();
        let mut fresh = ways[n].len();
        loop {
            let lead = together(&grid, &landing[n], &ways[n], &mut mark);
            // The lot with the fewest cells looks for the others.
            let mut lots: Vec<(usize, usize)> = Vec::new();
            let mut k = 0;
            while k < lead.len() {
                let size = if k < pads { landing[n][k].len() } else { ways[n][k - pads].cells.len() };
                let mut found = false;
                for lot in &mut lots {
                    if lot.0 == lead[k] {
                        lot.1 += size;
                        found = true;
                    }
                }
                if !found {
                    lots.push((lead[k], size));
                }
                k += 1;
            }
            let mut best: Option<(usize, usize)> = None;
            for lot in &lots {
                if !stuck.contains(&lot.0) {
                    best = match best {
                        Some((_, size)) if size <= lot.1 => best,
                        _ => Some(*lot),
                    };
                }
            }
            left[n] = lots.len() - 1;
            let Some((lot, _)) = best else {
                break;
            };
            if lots.len() == 1 {
                break;
            }
            let (mut starts, mut goals) = (Vec::new(), Vec::new());
            let mut k = 0;
            while k < lead.len() {
                let these = if k < pads { &landing[n][k] } else { &ways[n][k - pads].cells };
                for cell in these {
                    if lead[k] == lot { starts.push(*cell) } else { goals.push(*cell) }
                }
                k += 1;
            }
            match search.find(&grid, &prices, !net.heavy, &starts, &goals) {
                Some(found) => {
                    let mut made = Vec::new();
                    pieces(&grid, net, &found, &mut made);
                    if net.heavy {
                        let mut k = 0;
                        while k < pads {
                            for cell in &found {
                                if landing[n][k].contains(cell) {
                                    made.push(Piece::Plate(cover(&grid, net, &net.pads[k], *cell)));
                                    break;
                                }
                            }
                            k += 1;
                        }
                    }
                    let mut shapes = Vec::new();
                    for piece in &made {
                        shapes.push(boxes(piece));
                    }
                    ways[n].push(Way { cells: found, pieces: made, shapes, barred: Vec::new() });
                }
                None => stuck.push(lot),
            }
        }
        // Whatever is in the way of the new copper is taken up.
        while fresh < ways[n].len() {
            let mut m = 0;
            while m < task.nets.len() {
                if m == n || ways[m].len() == 0 {
                    m += 1;
                    continue;
                }
                let off = least(net, &task.nets[m]);
                let through = see_through(net.kind, task.nets[m].kind);
                let mut w = 0;
                let mut took = false;
                while w < ways[m].len() {
                    let mut hit = false;
                    for here in &ways[n][fresh].shapes {
                        for there in &ways[m][w].shapes {
                            if close(here, there, off, through) {
                                hit = true;
                                let spot = Shape {
                                    x0: if here.x0 > there.x0 { here.x0 } else { there.x0 },
                                    y0: if here.y0 > there.y0 { here.y0 } else { there.y0 },
                                    x1: if here.x1 < there.x1 { here.x1 } else { there.x1 },
                                    y1: if here.y1 < there.y1 { here.y1 } else { there.y1 },
                                    ..*here
                                };
                                remember(&grid, &mut past, &spot, here.front, here.back, if net.heavy && task.nets[m].heavy { 60 } else { 5 });
                            }
                        }
                    }
                    if hit {
                        let _ = ways[m].remove(w);
                        took = true;
                    } else {
                        w += 1;
                    }
                }
                if took {
                    ripped[m] += 1;
                    if !waits[m] {
                        waits[m] = true;
                        queue.push(m);
                    }
                }
                m += 1;
            }
            fresh += 1;
        }
    }
    // What is still in the line may have pads that nothing joins.
    let mut open = Vec::new();
    let mut copper = Vec::new();
    let mut n = 0;
    while n < task.nets.len() {
        let pads = task.nets[n].pads.len();
        if waits[n] {
            let lead = together(&grid, &landing[n], &ways[n], &mut mark);
            let mut lots: Vec<usize> = Vec::new();
            for lot in lead {
                if !lots.contains(&lot) {
                    lots.push(lot);
                }
            }
            left[n] = lots.len() - 1;
        }
        if pads > 1 && left[n] > 0 {
            open.push((n, left[n]));
        }
        let mut all = Vec::new();
        for way in &ways[n] {
            for piece in &way.pieces {
                all.push(piece.clone());
            }
        }
        copper.push(all);
        n += 1;
    }
    Routed { copper, open, tries, line: waiting, wide: if settled != 0 || wide == 0 { settled } else { tries } }
}

/// Where two nets met, it costs more to pass from now on.
fn remember(grid: &Grid, past: &mut Vec<u32>, spot: &Shape, front: bool, back: bool, more: u32) {
    let (x0, x1) = if spot.x0 < spot.x1 { (spot.x0, spot.x1) } else { (spot.x1, spot.x0) };
    let (y0, y1) = if spot.y0 < spot.y1 { (spot.y0, spot.y1) } else { (spot.y1, spot.y0) };
    let mut y = (if y0 < 0 { 0 } else { y0 / GRID }) as usize;
    while y < grid.down && y as i64 * GRID <= y1 {
        let mut x = (if x0 < 0 { 0 } else { x0 / GRID }) as usize;
        while x < grid.across && x as i64 * GRID <= x1 {
            let cell = y * grid.across + x;
            if front && past[cell] < 80 * more {
                past[cell] += more;
            }
            if back && past[grid.cells() + cell] < 80 * more {
                past[grid.cells() + cell] += more;
            }
            x += 1;
        }
        y += 1;
    }
}
