//! The schematic: which block a part is in, where its symbol stands, and the way of every wire. viewer/sheet.py.
//!
//! `sheets/<device>.json` may say where the parts of a block stand. Nothing depends on it: a part that it doesn't know
//! gets a place near what it joins, and a device with no such file gets blocks of its own. The wires always come from
//! the device file, never from the hints. A wire that finds no way becomes two labels, so a net is never lost.
//!
//! The router's costs (a step 1, a bend 2.2, a crossing 5, a step beside another net's pin 0.6) and the symbols'
//! geometry are method, and stay here. Each choice below is made in the order that the Python makes it, so that the
//! same ties fall the same way: the result is the same drawing to the last digit that the page keeps.

use crate::facts::{Facts, Sheet, Type};
use crate::py::{self, Fault};
use crate::symbols::{self, word_box, wide, Op, Pin, Symbol};
use pyjson::Value;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// The four ways, in the order that the Python numbers them: right, down, left, up.
pub const WAYS: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

type Box4 = [f64; 4];
type Point = (i64, i64);

/// A pin of a part, as the sheet needs it.
#[derive(Clone)]
pub struct PartPin {
    pub name: String,
    pub net: Option<String>,
    pub role: String,
}

/// A part, as the sheet needs it: its reference, its kind of symbol, its value as shown, its pins and its sides.
#[derive(Clone)]
pub struct Part {
    pub reference: String,
    pub sym: String,
    pub shown: String,
    pub pins: Vec<PartPin>,
    pub sides: Vec<(String, Vec<String>)>,
}

fn named(net: &Option<String>) -> bool {
    match net {
        Some(n) => !n.is_empty(),
        None => false,
    }
}

pub fn is_ground(sheet: &Sheet, net: &str) -> bool {
    let up = py::upper(net);
    if up.contains(sheet.ground_has.as_str()) {
        return true;
    }
    for g in &sheet.grounds {
        if *g == up {
            return true;
        }
    }
    false
}

fn meets(b: &Box4, x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
    x0 < b[2] && b[0] < x1 && y0 < b[3] && b[1] < y1
}

// ---- the symbol of a part

fn fullmatch(pattern: &str, text: &str) -> Result<bool, Fault> {
    Ok(pyre::compile(pattern, 0)?.fullmatch(text).is_some())
}

/// The symbol of a part. A part whose pins don't suit its symbol is a box with the pins' names. `where_` is the hints'
/// dict for the part, or an empty one.
pub fn make(ty: &Type, part: &Part, where_: &Value) -> Result<Symbol, Fault> {
    let reference = part.reference.as_str();
    let sym = part.sym.as_str();
    let mut names: Vec<String> = Vec::new();
    for p in &part.pins {
        names.push(p.name.clone());
    }
    let sides = &part.sides;
    let has_left = where_.get("left").is_some();
    if names.len() == 2 && !has_left {
        match sym {
            "resistor" => return Ok(symbols::resistor(reference, &names)),
            "capacitor" => return Ok(symbols::capacitor(reference, &names)),
            "coil" => return Ok(symbols::coil(reference, &names)),
            "fuse" => return Ok(symbols::fuse(reference, &names)),
            "varistor" => return Ok(symbols::varistor(reference, &names)),
            "thermistor" => return Ok(symbols::thermistor(reference, &names)),
            "crystal" => return Ok(symbols::crystal(reference, &names)),
            _ => {}
        }
        if sym == "diode" || sym == "led" {
            let keep = py::upper(&names[0]).starts_with('K') || py::upper(&names[1]).starts_with('A');
            let order = if keep { names.clone() } else { vec![names[1].clone(), names[0].clone()] };
            return Ok(symbols::diode(reference, &order, sym == "led"));
        }
        if sym != "connector" && sym != "chip" {
            return Ok(symbols::plain_two(reference, &names));
        }
    }
    if sym == "transistor" && names.len() == 3 {
        let mut upper: Vec<(String, String)> = Vec::new();
        for n in &names {
            let u = py::upper(n);
            let mut found = false;
            for pair in upper.iter_mut() {
                if pair.0 == u {
                    pair.1 = n.clone();
                    found = true;
                }
            }
            if !found {
                upper.push((u, n.clone()));
            }
        }
        for (g, d, s) in [("G", "D", "S"), ("B", "C", "E")] {
            if upper.len() == 3 {
                let get = |k: &str| -> Option<String> {
                    for (u, n) in &upper {
                        if u.as_str() == k {
                            return Some(n.clone());
                        }
                    }
                    None
                };
                if let (Some(gn), Some(dn), Some(sn)) = (get(g), get(d), get(s)) {
                    return Ok(symbols::transistor(reference, &gn, &dn, &sn));
                }
            }
        }
    }
    let mut pairs = 0;
    for s in sides {
        if s.1.len() == 2 {
            pairs += 1;
        }
    }
    if sym == "transformer" && sides.len() >= 2 && pairs == sides.len() {
        let mut lists = Vec::new();
        for s in sides {
            lists.push(s.1.clone());
        }
        return Ok(symbols::transformer(reference, &lists));
    }
    if (sym == "choke" || sym == "coil") && sides.len() == 2 && pairs == 2 {
        let lists = vec![sides[0].1.clone(), sides[1].1.clone()];
        return Ok(symbols::choke(reference, &lists));
    }
    if sym == "relay" {
        let mut coils: Vec<Vec<String>> = Vec::new();
        let mut rest: Vec<Vec<String>> = Vec::new();
        for s in sides {
            let is_coil = py::lower(&s.0).contains("coil");
            if is_coil && s.1.len() == 2 {
                coils.push(s.1.clone());
            }
            if !is_coil && (s.1.len() == 2 || s.1.len() == 3) {
                rest.push(s.1.clone());
            }
        }
        if sides.is_empty() {
            let mut coil = Vec::new();
            for n in &names {
                if fullmatch("A[12]", &py::upper(n))? {
                    coil.push(n.clone());
                }
            }
            if coil.is_empty() {
                for n in &names {
                    if fullmatch("COIL.*", &py::upper(n))? {
                        coil.push(n.clone());
                    }
                }
            }
            let mut others = Vec::new();
            for n in &names {
                if !coil.contains(n) {
                    others.push(n.clone());
                }
            }
            if coil.len() == 2 && (others.len() == 2 || others.len() == 3) {
                coils = vec![coil];
                rest = vec![others];
            }
        }
        let mut count = 2;
        for r in &rest {
            count += r.len();
        }
        if coils.len() == 1 && !rest.is_empty() && count == names.len() {
            return Ok(symbols::relay(reference, &coils[0], &rest));
        }
    }
    let mut left: Vec<String> = Vec::new();
    let mut right: Vec<String> = Vec::new();
    let given_left = match where_.get("left") {
        Some(Value::Null) | None => None,
        Some(v) => Some(v),
    };
    match given_left {
        None => {
            if sym == "connector" {
                right = names.clone();
            } else {
                for pin in &part.pins {
                    let r = pin.role.as_str();
                    if r == "output" || r == "power_out" || r == "pulls" || r == "unused" {
                        right.push(pin.name.clone());
                    } else {
                        left.push(pin.name.clone());
                    }
                }
                while left.len() > right.len() + 1 && left.len() > 4 {
                    let last = left.pop().unwrap_or_default();
                    right.push(last);
                }
            }
        }
        Some(listed) => {
            let pick = |v: &Value| -> Result<Vec<String>, Fault> {
                let mut out = Vec::new();
                match v {
                    Value::List(items) => {
                        for item in items {
                            match item {
                                Value::Text(n) => out.push(if names.contains(n) { n.clone() } else { String::new() }),
                                _ => out.push(String::new()),
                            }
                        }
                    }
                    Value::Null => {}
                    _ => return Err(format!("the hints' left or right of {} is not a list", reference)),
                }
                Ok(out)
            };
            left = pick(listed)?;
            right = match where_.get("right") {
                Some(v) => {
                    if v.truthy() {
                        pick(v)?
                    } else {
                        Vec::new()
                    }
                }
                None => Vec::new(),
            };
            for pin in &part.pins {
                if !left.contains(&pin.name) && !right.contains(&pin.name) {
                    if pin.net.is_none() || right.len() < left.len() {
                        right.push(pin.name.clone());
                    } else {
                        left.push(pin.name.clone());
                    }
                }
            }
        }
    }
    let width = match where_.get("w") {
        Some(v) if v.truthy() => match pyjson::number(v) {
            Some(n) => Some(n.float()),
            None => return Err(format!("the hints' w of {} is not a number", reference)),
        },
        _ => None,
    };
    Ok(symbols::chip(ty, reference, &left, &right, width))
}

// ---- a net's name at the end of a wire

#[derive(Clone)]
pub struct Tag {
    pub net: String,
    pub x: f64,
    pub y: f64,
    pub way: (i64, i64),
    pub port: bool,
    pub ground: bool,
    pub bounds: Box4,
}

fn max2(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

impl Tag {
    /// The way says where the name stands from the wire's end.
    pub fn new(facts: &Facts, net: &str, x: f64, y: f64, way: (i64, i64), port: bool) -> Tag {
        let w = wide(&facts.ty, net, py::float_of_value(&facts.ty.tag)) + 0.8;
        let h = 1.6;
        let (dx, dy) = way;
        let ground = is_ground(&facts.sheet, net) && dy > 0;
        let bounds = if ground {
            let half = max2(w - 0.6, 1.6) / 2.0;
            [x - half, y + 0.3, x + half, y + 2.9]
        } else if dx != 0 {
            if dx > 0 {
                [x + 0.5, y - h / 2.0, x + 0.5 + w, y + h / 2.0]
            } else {
                [x - 0.5 - w, y - h / 2.0, x - 0.5, y + h / 2.0]
            }
        } else if dy > 0 {
            [x - w / 2.0, y + 0.5, x + w / 2.0, y + 0.5 + h]
        } else {
            [x - w / 2.0, y - 0.5 - h, x + w / 2.0, y - 0.5]
        };
        Tag { net: String::from(net), x, y, way, port, ground, bounds }
    }

    fn point(&self) -> Point {
        (self.x as i64, self.y as i64)
    }
}

// ---- the wires laid so far: a point's nets and the ways that each leaves it, in the order first laid

#[derive(Clone)]
pub struct Used {
    index: HashMap<Point, usize>,
    pub cells: Vec<(Point, Vec<(String, u8)>)>,
}

impl Used {
    fn new() -> Used {
        Used { index: HashMap::new(), cells: Vec::new() }
    }

    fn add(&mut self, at: Point, net: &str, way: usize) {
        let k = match self.index.get(&at) {
            Some(k) => *k,
            None => {
                self.cells.push((at, Vec::new()));
                self.index.insert(at, self.cells.len() - 1);
                self.cells.len() - 1
            }
        };
        let nets = &mut self.cells[k].1;
        for entry in nets.iter_mut() {
            if entry.0.as_str() == net {
                entry.1 |= 1 << way;
                return;
            }
        }
        nets.push((String::from(net), 1 << way));
    }

    fn at(&self, p: Point) -> Option<&Vec<(String, u8)>> {
        match self.index.get(&p) {
            Some(k) => Some(&self.cells[*k].1),
            None => None,
        }
    }

    fn ways(&self, p: Point, net: &str) -> u8 {
        if let Some(nets) = self.at(p) {
            for (n, ways) in nets {
                if n.as_str() == net {
                    return *ways;
                }
            }
        }
        0
    }

    fn has_net(&self, p: Point, net: &str) -> bool {
        if let Some(nets) = self.at(p) {
            for (n, _) in nets {
                if n.as_str() == net {
                    return true;
                }
            }
        }
        false
    }
}

fn count_ways(ways: u8) -> usize {
    let mut n = 0;
    let mut k = 0;
    while k < 4 {
        if ways & (1 << k) != 0 {
            n += 1;
        }
        k += 1;
    }
    n
}

/// A pin as the block sees it: which symbol, its name, its net, and its place and way rounded to the grid.
#[derive(Clone)]
struct At {
    name: String,
    net: Option<String>,
    x: i64,
    y: i64,
    dx: i64,
    dy: i64,
}

/// A queue entry of the way search, popped least first by (priority, count).
struct Entry {
    priority: f64,
    count: u64,
    cost: f64,
    i: i64,
    d: i64,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Entry) -> bool {
        self.priority == other.priority && self.count == other.count
    }
}

impl Eq for Entry {}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Entry) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Entry {
    // Reversed, so that the library's largest-first heap pops the least.
    fn cmp(&self, other: &Entry) -> std::cmp::Ordering {
        if self.priority < other.priority {
            std::cmp::Ordering::Greater
        } else if self.priority > other.priority {
            std::cmp::Ordering::Less
        } else {
            other.count.cmp(&self.count)
        }
    }
}

pub struct Block {
    pub key: String,
    pub name: Value,
    pub says: String,
    named: HashSet<String>,
    pub symbols: Vec<Symbol>,
    pub tags: Vec<Tag>,
    pub used: Used,
    via: Vec<(String, Vec<Point>)>,
    pub bounds: [i64; 4],
    across: i64,
    size: i64,
    shut: Vec<bool>,
    free: Vec<Vec<bool>>,
    owner: HashMap<Point, String>,
    pub total: f64,
    pub alone: Vec<(String, Point)>,
}

impl Block {
    fn new(width: i64, key: &str, name: Value, says: String, named: HashSet<String>) -> Block {
        Block {
            key: String::from(key),
            name,
            says,
            named,
            symbols: Vec::new(),
            tags: Vec::new(),
            used: Used::new(),
            via: Vec::new(),
            bounds: [0, 0, width, 10],
            across: 0,
            size: 0,
            shut: Vec::new(),
            free: Vec::new(),
            owner: HashMap::new(),
            total: 0.0,
            alone: Vec::new(),
        }
    }

    /// Whether a net is drawn as wires in this block, or as a name at each pin.
    fn wires_here(&self, net: &str) -> bool {
        !self.named.contains(net)
    }

    // ---- what is in the way

    fn solid(&self, ty: &Type) -> Vec<Box4> {
        let mut boxes = Vec::new();
        for s in &self.symbols {
            boxes.push([s.bounds[0] - 0.1, s.bounds[1] - 0.1, s.bounds[2] + 0.1, s.bounds[3] + 0.1]);
        }
        for t in &self.tags {
            boxes.push(t.bounds);
        }
        for s in &self.symbols {
            for w in &s.words {
                if w.class.as_str() != "pin" {
                    boxes.push(word_box(ty, w));
                }
            }
        }
        boxes
    }

    fn pins(&self) -> Vec<At> {
        let mut out = Vec::new();
        for s in &self.symbols {
            for (name, p) in &s.pins {
                out.push(At { name: name.clone(), net: s.net_of(name), x: py::round_even(p.x), y: py::round_even(p.y), dx: p.dx, dy: p.dy });
            }
        }
        out
    }

    fn index(&self, x: i64, y: i64) -> i64 {
        (y - self.bounds[1]) * self.across + x - self.bounds[0]
    }

    fn point(&self, i: i64) -> Point {
        (py::floor_mod(i, self.across) + self.bounds[0], py::floor_div(i, self.across) + self.bounds[1])
    }

    /// A list index as Python reads it: from the end where it is below 0.
    fn cell(&self, i: i64) -> Result<usize, Fault> {
        let k = if i < 0 { i + self.size } else { i };
        if k < 0 || k >= self.size {
            return Err(format!("a point of block {} is off its grid", self.key));
        }
        Ok(k as usize)
    }

    /// Marks the grid's points and steps that something stands on.
    fn ready(&mut self, ty: &Type) -> Result<(), Fault> {
        let [x0, y0, x1, y1] = self.bounds;
        self.across = x1 - x0 + 1;
        self.size = self.across * (y1 - y0 + 1);
        if self.size <= 0 {
            return Err(format!("block {} has no space for a grid", self.key));
        }
        let size = self.size as usize;
        let mut shut = vec![false; size];
        let mut free = vec![vec![true; size], vec![true; size], vec![true; size], vec![true; size]];
        let mut x = x0;
        while x <= x1 {
            let a = self.cell(self.index(x, y1))?;
            let b = self.cell(self.index(x, y0))?;
            free[1][a] = false;
            free[3][b] = false;
            x += 1;
        }
        let mut y = y0;
        while y <= y1 {
            let a = self.cell(self.index(x1, y))?;
            let b = self.cell(self.index(x0, y))?;
            free[0][a] = false;
            free[2][b] = false;
            y += 1;
        }
        for b in self.solid(ty) {
            let [bx0, by0, bx1, by1] = b;
            let xa = std::cmp::max(py::trunc(bx0) - 2, x0);
            let xb = std::cmp::min(py::trunc(bx1) + 3, x1);
            let ya = std::cmp::max(py::trunc(by0) - 2, y0);
            let yb = std::cmp::min(py::trunc(by1) + 3, y1);
            let mut x = xa;
            while x <= xb {
                let mut y = ya;
                while y <= yb {
                    let raw = self.index(x, y);
                    let i = self.cell(raw)?;
                    let (fx, fy) = (x as f64, y as f64);
                    if bx0 < fx && fx < bx1 && by0 < fy && fy < by1 {
                        shut[i] = true;
                    }
                    if x < x1 && bx0 < fx + 1.0 && fx < bx1 && by0 < fy && fy < by1 {
                        free[0][i] = false;
                        let k = self.cell(raw + 1)?;
                        free[2][k] = false;
                    }
                    if y < y1 && by0 < fy + 1.0 && fy < by1 && bx0 < fx && fx < bx1 {
                        free[1][i] = false;
                        let k = self.cell(raw + self.across)?;
                        free[3][k] = false;
                    }
                    y += 1;
                }
                x += 1;
            }
        }
        self.shut = shut;
        self.free = free;
        let mut owner = HashMap::new();
        for p in self.pins() {
            let who = match &p.net {
                Some(n) if !n.is_empty() => n.clone(),
                _ => String::from("-"),
            };
            owner.insert((p.x, p.y), who);
        }
        for t in &self.tags {
            owner.insert(t.point(), t.net.clone());
        }
        self.owner = owner;
        Ok(())
    }

    /// The cheapest way from a point to any of the goals. Bends and crossings cost extra.
    fn way_to(&self, net: &str, start: Point, goals: &HashSet<Point>) -> Result<Option<Vec<Point>>, Fault> {
        if goals.contains(&start) {
            return Ok(Some(vec![start]));
        }
        let across = self.across;
        let moves = [1, across, -1, -across];
        let mut gx0 = i64::MAX;
        let mut gx1 = i64::MIN;
        let mut gy0 = i64::MAX;
        let mut gy1 = i64::MIN;
        let mut aim: HashSet<i64> = HashSet::new();
        for g in goals {
            gx0 = std::cmp::min(gx0, g.0);
            gx1 = std::cmp::max(gx1, g.0);
            gy0 = std::cmp::min(gy0, g.1);
            gy1 = std::cmp::max(gy1, g.1);
            aim.insert(self.index(g.0, g.1));
        }
        let [x0, y0, x1, y1] = self.bounds;
        // Other nets' pins, and the points beside them.
        let mut wall: HashSet<i64> = HashSet::new();
        let mut crowd: HashMap<i64, f64> = HashMap::new();
        for (p, owner) in &self.owner {
            let (x, y) = *p;
            if owner.as_str() != net && x0 <= x && x <= x1 && y0 <= y && y <= y1 {
                let i = self.index(x, y);
                wall.insert(i);
                for step in moves {
                    let k = i + step;
                    let was = match crowd.get(&k) {
                        Some(v) => *v,
                        None => 0.0,
                    };
                    // crowd.get(k, 0) + .6: the int 0 and .6 make .6.
                    crowd.insert(k, if crowd.contains_key(&k) { was + 0.6 } else { 0.6 });
                }
            }
        }
        // Other nets' bends and ends, and the way that their straight wires run.
        let mut block: HashSet<i64> = HashSet::new();
        let mut cross: HashMap<i64, i64> = HashMap::new();
        for (p, nets) in &self.used.cells {
            for (other, ways) in nets {
                if other.as_str() != net {
                    let i = self.index(p.0, p.1);
                    if *ways == 0b0101 && !cross.contains_key(&i) {
                        cross.insert(i, 0);
                    } else if *ways == 0b1010 && !cross.contains_key(&i) {
                        cross.insert(i, 1);
                    } else {
                        block.insert(i);
                    }
                }
            }
        }
        for i in &wall {
            block.insert(*i);
        }
        let rest = |i: i64| -> f64 {
            let (x, y) = self.point(i);
            let a = std::cmp::max(std::cmp::max(gx0 - x, 0), x - gx1);
            let b = std::cmp::max(std::cmp::max(gy0 - y, 0), y - gy1);
            (a + b) as f64
        };
        let first = self.index(start.0, start.1);
        let mut best: HashMap<(i64, i64), f64> = HashMap::new();
        let mut back: HashMap<(i64, i64), (i64, i64)> = HashMap::new();
        let mut heap: BinaryHeap<Entry> = BinaryHeap::new();
        heap.push(Entry { priority: rest(first), count: 0, cost: 0.0, i: first, d: -1 });
        let mut n: u64 = 0;
        while let Some(entry) = heap.pop() {
            let Entry { cost, i, d, .. } = entry;
            if aim.contains(&i) {
                let mut out = Vec::new();
                let mut at = Some((i, d));
                while let Some(here) = at {
                    out.push(self.point(here.0));
                    at = match back.get(&here) {
                        Some(b) => Some(*b),
                        None => None,
                    };
                }
                out.reverse();
                return Ok(Some(out));
            }
            if let Some(known) = best.get(&(i, d)) {
                if cost > *known {
                    continue;
                }
            }
            let straight = cross.contains_key(&i);
            let mut e: i64 = 0;
            while e < 4 {
                let eu = e as usize;
                let turned_back = d >= 0 && ((e + 2) % 4 == d || (straight && e != d));
                if turned_back || !self.free[eu][self.cell(i)?] {
                    e += 1;
                    continue;
                }
                let j = i + moves[eu];
                if block.contains(&j) || (self.shut[self.cell(j)?] && !aim.contains(&j)) {
                    e += 1;
                    continue;
                }
                let mut new = cost + 1.0;
                if let Some(c) = crowd.get(&j) {
                    new = new + *c;
                }
                if let Some(c) = cross.get(&j) {
                    if *c == e % 2 || aim.contains(&j) {
                        e += 1;
                        continue; // crossing is only fair where the other wire runs straight across
                    }
                    new += 5.0;
                }
                if d >= 0 && e != d {
                    new += 2.2;
                }
                let known = match best.get(&(j, e)) {
                    Some(v) => *v,
                    None => 1e9,
                };
                if new < known - 1e-9 {
                    best.insert((j, e), new);
                    back.insert((j, e), (i, d));
                    n += 1;
                    heap.push(Entry { priority: new + rest(j), count: n, cost: new, i: j, d: e });
                }
                e += 1;
            }
        }
        Ok(None)
    }

    fn lay(&mut self, net: &str, way: &[Point]) -> Result<(), Fault> {
        let mut k = 0;
        while k + 1 < way.len() {
            let (ax, ay) = way[k];
            let (bx, by) = way[k + 1];
            let step = (bx - ax, by - ay);
            let mut d = 4;
            let mut w = 0;
            while w < 4 {
                if WAYS[w] == step {
                    d = w;
                    break;
                }
                w += 1;
            }
            if d == 4 {
                return Err(String::from("a wire's step is not one of the four ways"));
            }
            self.used.add((ax, ay), net, d);
            self.used.add((bx, by), net, (d + 2) % 4);
            k += 1;
        }
        Ok(())
    }

    fn cost_of(way: &[Point]) -> f64 {
        let mut bends = 0;
        let mut k = 0;
        while k + 2 < way.len() {
            let (a, b, c) = (way[k], way[k + 1], way[k + 2]);
            if (b.0 - a.0, b.1 - a.1) != (c.0 - b.0, c.1 - b.1) {
                bends += 1;
            }
            k += 1;
        }
        (way.len() as f64) + 2.2 * (bends as f64)
    }

    fn via_of(&self, net: &str) -> Vec<Point> {
        for (n, points) in &self.via {
            if n.as_str() == net {
                return points.clone();
            }
        }
        Vec::new()
    }

    /// Joins each net's ends. Gives what it cost, and the ends that stayed alone.
    fn route(&mut self, nets: &[(String, Vec<Point>)]) -> Result<(f64, Vec<(String, Point)>), Fault> {
        self.used = Used::new();
        let mut total = 0.0;
        let mut alone = Vec::new();
        for (net, ends) in nets {
            let mut points = ends.clone();
            points.sort();
            points.dedup();
            if points.len() < 2 {
                continue;
            }
            // The two ends that are nearest to each other begin the net, and the nearest of the rest joins in turn.
            let mut first = points[0];
            let mut first_key = i64::MAX;
            for p in &points {
                let mut dists: Vec<i64> = Vec::new();
                for q in &points {
                    dists.push((p.0 - q.0).abs() + (p.1 - q.1).abs());
                }
                dists.sort();
                let key = dists[1];
                if key < first_key {
                    first_key = key;
                    first = *p;
                }
            }
            // Where the hints give a way, it comes before all else.
            let via = self.via_of(net);
            if !via.is_empty() {
                first = via[0];
            }
            let mut tree: HashSet<Point> = HashSet::new();
            tree.insert(first);
            let mut tree_list: Vec<Point> = vec![first];
            let mut left: Vec<Point> = Vec::new();
            for p in &points {
                if *p != first {
                    left.push(*p);
                }
            }
            while !left.is_empty() {
                if tree.len() == 1 && via.len() > 1 {
                    let second = via[1];
                    left.sort_by(|a, b| ((*a != second), *a).cmp(&((*b != second), *b)));
                } else {
                    let mut keyed: Vec<(i64, Point)> = Vec::new();
                    for p in &left {
                        let mut near = i64::MAX;
                        for t in &tree_list {
                            let dist = (p.0 - t.0).abs() + (p.1 - t.1).abs();
                            if dist < near {
                                near = dist;
                            }
                        }
                        keyed.push((near, *p));
                    }
                    keyed.sort();
                    left = Vec::new();
                    for (_, p) in keyed {
                        left.push(p);
                    }
                }
                let point = left.remove(0);
                match self.way_to(net, point, &tree)? {
                    None => {
                        alone.push((net.clone(), point));
                        total += 400.0;
                    }
                    Some(way) => {
                        self.lay(net, &way)?;
                        total += Block::cost_of(&way);
                        for p in way {
                            if tree.insert(p) {
                                tree_list.push(p);
                            }
                        }
                    }
                }
            }
        }
        Ok((total, alone))
    }

    /// The points that each wired net has to join, in the order first met.
    fn ends(&self) -> Vec<(String, Vec<Point>)> {
        let mut nets: Vec<(String, Vec<Point>)> = Vec::new();
        let mut add = |nets: &mut Vec<(String, Vec<Point>)>, net: &str, p: Point| {
            for entry in nets.iter_mut() {
                if entry.0.as_str() == net {
                    entry.1.push(p);
                    return;
                }
            }
            nets.push((String::from(net), vec![p]));
        };
        for p in self.pins() {
            if let Some(n) = &p.net {
                if !n.is_empty() && self.wires_here(n) {
                    add(&mut nets, n, (p.x, p.y));
                }
            }
        }
        for t in &self.tags {
            if t.port {
                add(&mut nets, &t.net, t.point());
            }
        }
        for (net, points) in &self.via {
            for entry in nets.iter_mut() {
                if entry.0 == *net {
                    for p in points {
                        entry.1.push(*p);
                    }
                }
            }
        }
        nets
    }

    pub fn best_route(&mut self, ty: &Type, tries: usize) -> Result<f64, Fault> {
        self.ready(ty)?;
        let nets = self.ends();
        let reach = |item: &(String, Vec<Point>)| -> i64 {
            let mut xa = i64::MAX;
            let mut xb = i64::MIN;
            let mut ya = i64::MAX;
            let mut yb = i64::MIN;
            for p in &item.1 {
                xa = std::cmp::min(xa, p.0);
                xb = std::cmp::max(xb, p.0);
                ya = std::cmp::min(ya, p.1);
                yb = std::cmp::max(yb, p.1);
            }
            xb - xa + yb - ya
        };
        let mut order = nets.clone();
        order.sort_by(|a, b| (reach(a), a.0.as_bytes()).cmp(&(reach(b), b.0.as_bytes())));
        let mut best: Option<(f64, Vec<(String, Point)>, Used)> = None;
        let mut attempt = 0;
        while attempt < tries {
            let (total, alone) = self.route(&order)?;
            let better = match &best {
                None => true,
                Some(b) => total < b.0 - 1e-9,
            };
            if better {
                best = Some((total, alone.clone(), self.used.clone()));
            }
            if !alone.is_empty() {
                let mut first_nets: HashSet<String> = HashSet::new();
                for (net, _) in &alone {
                    first_nets.insert(net.clone());
                }
                let mut front = Vec::new();
                let mut back = Vec::new();
                for item in order {
                    if first_nets.contains(&item.0) {
                        front.push(item);
                    } else {
                        back.push(item);
                    }
                }
                front.append(&mut back);
                order = front;
            } else {
                let len = std::cmp::max(order.len(), 1);
                let k = (attempt * 5 + 1) % len;
                if attempt % 2 == 1 {
                    let k = std::cmp::min(k, order.len());
                    let mut turned: Vec<(String, Vec<Point>)> = Vec::new();
                    for item in &order[k..] {
                        turned.push(item.clone());
                    }
                    for item in &order[..k] {
                        turned.push(item.clone());
                    }
                    order = turned;
                } else {
                    order.reverse();
                }
            }
            attempt += 1;
        }
        if let Some((total, alone, used)) = best {
            self.total = total;
            self.alone = alone;
            self.used = used;
        }
        Ok(self.total)
    }

    // ---- placing

    fn add(&mut self, ty: &Type, mut symbol: Symbol, nets: Vec<(String, Option<String>)>, value: &str, side: &str) {
        symbol.nets = nets;
        if !side.is_empty() {
            symbol.name(ty, value, side);
        }
        self.symbols.push(symbol);
    }

    /// All that takes space: symbols, words, names, pins and wires. With `space_for_names`, also the place beside
    /// each pin where its net's name would stand, should no wire find a way to it.
    fn stands(&self, facts: &Facts, space_for_names: bool) -> Vec<Box4> {
        let mut out = self.solid(&facts.ty);
        let pins = self.pins();
        for p in &pins {
            let (x, y) = (p.x as f64, p.y as f64);
            out.push([x, y, x, y]);
        }
        for (p, nets) in &self.used.cells {
            let (x, y) = (p.0 as f64, p.1 as f64);
            for (_, ways) in nets {
                let mut d = 0;
                while d < 4 {
                    if ways & (1 << d) != 0 {
                        let (dx, dy) = WAYS[d];
                        let (hx, hy) = (x + (dx as f64) / 2.0, y + (dy as f64) / 2.0);
                        out.push([lesser(x, hx), lesser(y, hy), max2(x, hx), max2(y, hy)]);
                    }
                    d += 1;
                }
            }
        }
        if space_for_names {
            let mut named: HashSet<Point> = HashSet::new();
            for t in &self.tags {
                named.insert(t.point());
            }
            for p in &pins {
                if let Some(n) = &p.net {
                    if !n.is_empty() && !named.contains(&(p.x, p.y)) {
                        out.push(Tag::new(facts, n, p.x as f64, p.y as f64, (p.dx, p.dy), false).bounds);
                    }
                }
            }
        }
        out
    }

    fn clear(&self, b: &Box4, gap: f64, among: &[Box4]) -> bool {
        let (x0, y0, x1, y1) = (b[0] - gap, b[1] - gap, b[2] + gap, b[3] + gap);
        for other in among {
            if meets(other, x0, y0, x1, y1) {
                return false;
            }
        }
        true
    }

    /// Puts a net's name at a pin, on the pin's own side if there is space.
    fn tag_pin(&mut self, facts: &Facts, net: &str, x: i64, y: i64, way: (i64, i64), port: bool) {
        let among = self.stands(facts, false);
        let mut ways = vec![way];
        for w in WAYS {
            if w != way {
                ways.push(w);
            }
        }
        for d in ways {
            let tag = Tag::new(facts, net, x as f64, y as f64, d, port);
            if self.clear(&tag.bounds, 0.05, &among) {
                self.tags.push(tag);
                return;
            }
        }
        self.tags.push(Tag::new(facts, net, x as f64, y as f64, way, port));
    }

    /// A free place for a net's name, near one of its pins or its wires.
    fn find_spot(&self, facts: &Facts, net: &str) -> Result<Option<(i64, i64, i64, (i64, i64))>, Fault> {
        let mut points: Vec<Point> = Vec::new();
        for (p, _) in &self.used.cells {
            if self.used.has_net(*p, net) {
                points.push(*p);
            }
        }
        for p in self.pins() {
            if let Some(n) = &p.net {
                if n.as_str() == net {
                    points.push((p.x, p.y));
                }
            }
        }
        points.sort();
        points.dedup();
        let among = self.stands(facts, false);
        let width = facts.sheet.width as f64;
        let mut best: Option<(i64, i64, i64, (i64, i64))> = None;
        for (px, py_) in points {
            let mut r: i64 = 0;
            while r < 9 {
                let mut dx = -r;
                while dx <= r {
                    for dy in set_order(r - dx.abs()) {
                        let (x, y) = (px + dx, py_ + dy);
                        if let Some(b) = &best {
                            if r >= b.0 {
                                continue;
                            }
                        }
                        if self.used.at((x, y)).is_some() && !self.used.has_net((x, y), net) {
                            continue;
                        }
                        if let Some(o) = self.owner.get(&(x, y)) {
                            if o.as_str() != net {
                                continue;
                            }
                        }
                        if !(self.bounds[0] <= x && x <= self.bounds[2] && self.bounds[1] <= y && y <= self.bounds[3]) {
                            continue;
                        }
                        if self.shut[self.cell(self.index(x, y))?] {
                            continue;
                        }
                        for way in [(1, 0), (-1, 0), (0, -1), (0, 1)] {
                            let tag = Tag::new(facts, net, x as f64, y as f64, way, true);
                            let b = tag.bounds;
                            if b[0] < 0.4 || b[2] > width - 0.4 || b[1] < 0.4 || !self.clear(&b, 0.2, &among) {
                                continue;
                            }
                            best = Some((r, x, y, way));
                            break;
                        }
                    }
                    dx += 1;
                }
                r += 1;
            }
        }
        Ok(best)
    }
}

/// The order in which CPython walks the set `{k, -k}` (as `{r - abs(dx), abs(dx) - r}`) for 0 ≤ k ≤ 8: its table
/// of 8 slots holds a small int at its own value modulo 8 (and -1 at 6, as hash(-1) is -2), so 5, 6 and 7 come
/// after their negatives, 4 and 8 meet their negatives' slot and keep it.
fn set_order(k: i64) -> Vec<i64> {
    if k == 0 {
        vec![0]
    } else if k >= 5 && k <= 7 {
        vec![-k, k]
    } else {
        vec![k, -k]
    }
}

fn lesser(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

fn wrap(ty: &Type, text: &str, size: f64, width: f64) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in py::words(text) {
        if !line.is_empty() {
            let joined = format!("{} {}", line, word);
            if wide(ty, &joined, size) > width {
                lines.push(line);
                line = String::new();
            }
        }
        line = py::strip(&format!("{} {}", line, word));
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn side_for(rot: i64, sym: &str, two: bool) -> &'static str {
    if (two && py::floor_mod(rot, 180) != 0) || sym == "transistor" {
        "r"
    } else {
        "s"
    }
}

fn nets_of(part: &Part) -> Vec<(String, Option<String>)> {
    let mut nets: Vec<(String, Option<String>)> = Vec::new();
    for p in &part.pins {
        let mut found = false;
        for entry in nets.iter_mut() {
            if entry.0 == p.name {
                entry.1 = p.net.clone();
                found = true;
            }
        }
        if !found {
            nets.push((p.name.clone(), p.net.clone()));
        }
    }
    nets
}

fn net_named(nets: &[(String, Option<String>)], name: &str) -> Option<String> {
    for (n, net) in nets {
        if n.as_str() == name {
            return net.clone();
        }
    }
    None
}

/// A place for a part that the hints don't know: near what it joins, where nothing stands yet.
fn place_auto(facts: &Facts, block: &mut Block, part: &Part) -> Result<(), Fault> {
    let ty = &facts.ty;
    let empty = Value::Object(Vec::new());
    let nets = nets_of(part);
    let mut values: HashSet<String> = HashSet::new();
    for (_, net) in &nets {
        if let Some(n) = net {
            values.insert(n.clone());
        }
    }
    let mut near: HashMap<String, Vec<Point>> = HashMap::new();
    for p in block.pins() {
        if let Some(n) = &p.net {
            if !n.is_empty() && values.contains(n) && block.wires_here(n) {
                near.entry(n.clone()).or_insert_with(Vec::new).push((p.x, p.y));
            }
        }
    }
    for (p, here) in &block.used.cells {
        for (net, _) in here {
            if values.contains(net) {
                near.entry(net.clone()).or_insert_with(Vec::new).push(*p);
            }
        }
    }
    let mut low = 0.0;
    let mut have_low = false;
    for b in block.solid(ty) {
        if !have_low || b[3] > low {
            low = b[3];
        }
        have_low = true;
    }
    for (p, _) in &block.used.cells {
        let y = p.1 as f64;
        if !have_low || y > low {
            low = y;
        }
        have_low = true;
    }
    if !have_low || 0.0 > low {
        low = 0.0;
    }
    let width = facts.sheet.width;
    let turns: Vec<i64> = if nets.len() == 2 { vec![0, 90, 180, 270] } else { vec![0] };
    let mirrors: Vec<bool> = if nets.len() > 2 { vec![false, true] } else { vec![false] };
    let among = block.stands(facts, true);
    let mut best: Option<(f64, i64, i64, i64, bool)> = None;
    let two_word = part.sym.as_str() == "transistor" || part.sym.as_str() == "relay";
    for rot in &turns {
        for mirror in &mirrors {
            let mut trial = make(ty, part, &empty)?.moved(0.0, 0.0, *rot, *mirror);
            trial.nets = nets.clone();
            let side = if py::floor_mod(*rot, 180) != 0 || two_word { "r" } else { "s" };
            trial.name(ty, &part.shown, side);
            let mut boxes: Vec<Box4> = vec![trial.bounds];
            for w in &trial.words {
                if w.class.as_str() != "pin" {
                    boxes.push(word_box(ty, w));
                }
            }
            let mut pins: Vec<(Option<String>, i64, i64)> = Vec::new();
            for (name, p) in &trial.pins {
                let net = net_named(&nets, name);
                pins.push((net.clone(), py::round_even(p.x), py::round_even(p.y)));
                let shown = match &net {
                    Some(n) if !n.is_empty() => n.clone(),
                    _ => String::from("x"),
                };
                boxes.push(Tag::new(facts, &shown, p.x, p.y, (p.dx, p.dy), false).bounds);
            }
            let mut whole = boxes[0];
            for b in &boxes[1..] {
                whole[0] = lesser(whole[0], b[0]);
                whole[1] = lesser(whole[1], b[1]);
                whole[2] = max2(whole[2], b[2]);
                whole[3] = max2(whole[3], b[3]);
            }
            let mut y = 1 - py::trunc(whole[1]);
            let y_end = py::trunc(low + 4.0 - whole[1]);
            while y < y_end {
                let mut x = 1 - py::trunc(whole[0]);
                let x_end = py::trunc((width - 1) as f64 - whole[2]) + 1;
                while x < x_end {
                    let mut cost = (y as f64) * 0.02;
                    for (net, px, py_) in &pins {
                        if let Some(n) = net {
                            if let Some(points) = near.get(n) {
                                let mut most = i64::MAX;
                                for (a, b) in points {
                                    let d = (px + x - a).abs() + (py_ + y - b).abs();
                                    if d < most {
                                        most = d;
                                    }
                                }
                                cost += most as f64;
                            }
                        }
                    }
                    if let Some(b) = &best {
                        if cost >= b.0 {
                            x += 1;
                            continue;
                        }
                    }
                    let (fx, fy) = (x as f64, y as f64);
                    let mut fits = true;
                    for b in &boxes {
                        let moved = [b[0] + fx, b[1] + fy, b[2] + fx, b[3] + fy];
                        if !block.clear(&moved, 0.3, &among) {
                            fits = false;
                            break;
                        }
                    }
                    if fits {
                        best = Some((cost, x, y, *rot, *mirror));
                    }
                    x += 1;
                }
                y += 1;
            }
        }
    }
    let (x, y, rot, mirror) = match best {
        Some((_, x, y, rot, mirror)) => (x, y, rot, mirror),
        None => (py::floor_div(width, 2), py::trunc(low) + 6, 0, false),
    };
    let symbol = make(ty, part, &empty)?.moved(x as f64, y as f64, rot, mirror);
    let side = if py::floor_mod(rot, 180) != 0 || two_word { "r" } else { "s" };
    block.add(ty, symbol, nets, &part.shown, side);
    Ok(())
}

/// A word of a part's place in the hints: its turn, a mirror, a side for its name, or its own box.
enum PlaceWord<'a> {
    Turn(i64),
    Mirror,
    Side(String),
    Box(&'a Value),
}

fn place_words(at: &[Value]) -> Result<Vec<PlaceWord<'_>>, Fault> {
    let mut out = Vec::new();
    for word in at {
        match word {
            Value::Object(_) => out.push(PlaceWord::Box(word)),
            Value::Int(text) => match text.parse::<i64>() {
                Ok(n) => out.push(PlaceWord::Turn(n)),
                Err(_) => return Err(format!("a turn of {} in the hints is too large", text)),
            },
            Value::Bool(b) => out.push(PlaceWord::Turn(if *b { 1 } else { 0 })),
            Value::Text(t) => {
                if t.as_str() == "mirror" {
                    out.push(PlaceWord::Mirror);
                } else {
                    out.push(PlaceWord::Side(t.clone()));
                }
            }
            _ => return Err(String::from("a word of a part's place in the hints is not a turn, a side, mirror or a box")),
        }
    }
    Ok(out)
}

/// `v[k]` of a list.
fn nth(v: &Value, k: usize) -> Option<&Value> {
    match v {
        Value::List(items) if k < items.len() => Some(&items[k]),
        _ => None,
    }
}

fn number_of(v: &Value, what: &str) -> Result<f64, Fault> {
    match pyjson::number(v) {
        Some(n) => Ok(n.float()),
        None => Err(format!("{} in the hints is not a number", what)),
    }
}

fn whole_of(v: &Value, what: &str) -> Result<i64, Fault> {
    let x = number_of(v, what)?;
    if x != x.trunc() {
        return Err(format!("{} in the hints is not a whole number of grid steps", what));
    }
    Ok(x as i64)
}

fn texts_in(v: Option<&Value>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(Value::List(items)) = v {
        for item in items {
            if let Value::Text(t) = item {
                out.push(t.clone());
            }
        }
    }
    out
}

/// One block of the hints, with only the parts that the device has.
struct Spec {
    id: String,
    name: Value,
    does: String,
    parts: Vec<(String, Value)>,
    raw: Value,
}

fn spec_part<'a>(spec: &'a Spec, reference: &str) -> Option<&'a Value> {
    for (r, at) in &spec.parts {
        if r.as_str() == reference {
            return Some(at);
        }
    }
    None
}

fn part_at<'a>(parts: &'a [Part], by_ref: &HashMap<String, usize>, r: &str) -> &'a Part {
    &parts[by_ref[r]]
}

/// Gives the blocks of the schematic, each with its symbols, wires and names. `fill` puts the device's figures in.
pub fn lay_out<F: Fn(&str) -> Result<String, Fault>>(facts: &Facts, parts: &[Part], hints: &Value, fill: F) -> Result<Vec<Value>, Fault> {
    let ty = &facts.ty;
    let sheet = &facts.sheet;
    let mut by_ref: HashMap<String, usize> = HashMap::new();
    let mut order_of: HashMap<String, usize> = HashMap::new();
    let mut k = 0;
    while k < parts.len() {
        by_ref.insert(parts[k].reference.clone(), k);
        if !order_of.contains_key(&parts[k].reference) {
            order_of.insert(parts[k].reference.clone(), k);
        }
        k += 1;
    }
    // Which parts each net joins, in the order first met.
    let mut joins: Vec<(String, Vec<String>)> = Vec::new();
    let mut join_at: HashMap<String, usize> = HashMap::new();
    for p in parts {
        for pin in &p.pins {
            if let Some(n) = &pin.net {
                if n.is_empty() {
                    continue;
                }
                let k = match join_at.get(n) {
                    Some(k) => *k,
                    None => {
                        joins.push((n.clone(), Vec::new()));
                        join_at.insert(n.clone(), joins.len() - 1);
                        joins.len() - 1
                    }
                };
                if !joins[k].1.contains(&p.reference) {
                    joins[k].1.push(p.reference.clone());
                }
            }
        }
    }
    let joined = |net: &str| -> Vec<String> {
        match join_at.get(net) {
            Some(k) => joins[*k].1.clone(),
            None => Vec::new(),
        }
    };
    let hints_empty = match hints {
        Value::Object(fields) => fields.is_empty(),
        _ => !hints.truthy(),
    };
    let mut flags: HashSet<String> = HashSet::new();
    for n in texts_in(hints.get("names_only")) {
        flags.insert(n);
    }
    if hints_empty {
        flags = HashSet::new();
        for (n, refs) in &joins {
            if refs.len() >= sheet.names_only_from {
                flags.insert(n.clone());
            }
        }
    }
    for (n, _) in &joins {
        if is_ground(sheet, n) {
            flags.insert(n.clone());
        }
    }

    let mut specs: Vec<Spec> = Vec::new();
    let mut home: HashMap<String, String> = HashMap::new();
    if let Some(Value::List(blocks)) = hints.get("blocks") {
        for raw in blocks {
            let id = match raw.get("id") {
                Some(Value::Text(t)) => t.clone(),
                _ => return Err(String::from("a block of the hints has no id")),
            };
            let mut kept = Vec::new();
            match raw.get("parts") {
                Some(Value::Object(fields)) => {
                    for (r, at) in fields {
                        if by_ref.contains_key(r) {
                            let mut found = false;
                            for entry in kept.iter_mut() {
                                let e: &mut (String, Value) = entry;
                                if e.0 == *r {
                                    e.1 = at.clone();
                                    found = true;
                                }
                            }
                            if !found {
                                kept.push((r.clone(), at.clone()));
                            }
                        }
                    }
                }
                _ => return Err(format!("block {} of the hints has no parts", id)),
            }
            if !kept.is_empty() {
                let name = match raw.get("name") {
                    Some(v) => v.clone(),
                    None => return Err(format!("block {} of the hints has no name", id)),
                };
                let does = match raw.get("does") {
                    Some(Value::Text(t)) => t.clone(),
                    None => String::new(),
                    Some(_) => return Err(format!("what block {} does is not a text", id)),
                };
                for (r, _) in &kept {
                    home.insert(r.clone(), id.clone());
                }
                specs.push(Spec { id, name, does, parts: kept, raw: raw.clone() });
            }
        }
    }

    // Parts that the hints don't know go to the block that they share the most with. A net that few parts share
    // says more.
    let mut strange: Vec<String> = Vec::new();
    for p in parts {
        if !home.contains_key(&p.reference) {
            strange.push(p.reference.clone());
        }
    }
    if specs.is_empty() {
        let mut anchors: Vec<String> = Vec::new();
        for r in &strange {
            if part_at(parts, &by_ref, r).pins.len() > 2 {
                anchors.push(r.clone());
            }
        }
        if anchors.is_empty() && !strange.is_empty() {
            anchors.push(strange[0].clone());
        }
        let dashes = pyre::compile("[^a-z0-9]+", 0)?;
        for r in anchors {
            let id = format!("{}{}", sheet.own_id, dashes.sub(&py::lower(&r), |_| String::from("-")));
            let name = py::replace(&sheet.own_name, "{ref}", &r);
            home.insert(r.clone(), id.clone());
            specs.push(Spec { id, name: Value::Text(name), does: String::new(), parts: Vec::new(), raw: Value::Object(Vec::new()) });
        }
    }
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let spec_index = |id: &str, specs: &Vec<Spec>| -> usize {
        let mut k = 0;
        while k < specs.len() {
            if specs[k].id.as_str() == id {
                return k;
            }
            k += 1;
        }
        specs.len()
    };
    let mut waiting: Vec<String> = Vec::new();
    for r in &strange {
        if !home.contains_key(r) {
            waiting.push(r.clone());
        }
    }
    let mut rounds = 0;
    while !waiting.is_empty() && rounds < 12 {
        let mut later = Vec::new();
        for r in &waiting {
            let mut score: Vec<(String, f64)> = Vec::new();
            let mut nets: Vec<String> = Vec::new();
            for p in &part_at(parts, &by_ref, r).pins {
                if let Some(n) = &p.net {
                    if !n.is_empty() && !nets.contains(n) {
                        nets.push(n.clone());
                    }
                }
            }
            nets.sort();
            for net in &nets {
                let others = joined(net);
                let share = (1.0 / (others.len() as f64)) * (if flags.contains(net) { 0.1 } else { 1.0 });
                for other in &others {
                    if other != r {
                        if let Some(b) = home.get(other) {
                            let mut found = false;
                            for entry in score.iter_mut() {
                                if entry.0 == *b {
                                    entry.1 = entry.1 + share;
                                    found = true;
                                }
                            }
                            if !found {
                                // score.get(b, 0) + share: the int 0 and the share make the share.
                                score.push((b.clone(), share));
                            }
                        }
                    }
                }
            }
            if !score.is_empty() {
                let mut pick = 0;
                let mut k = 1;
                while k < score.len() {
                    let a = &score[k];
                    let b = &score[pick];
                    let better = -a.1 < -b.1 || (-a.1 == -b.1 && spec_index(&a.0, &specs) < spec_index(&b.0, &specs));
                    if better {
                        pick = k;
                    }
                    k += 1;
                }
                home.insert(r.clone(), score[pick].0.clone());
            } else {
                later.push(r.clone());
            }
        }
        if later.len() == waiting.len() {
            break;
        }
        waiting = later;
        rounds += 1;
    }
    let last_id = specs[specs.len() - 1].id.clone();
    for r in &waiting {
        home.insert(r.clone(), last_id.clone());
    }

    let mut blocks = Vec::new();
    for spec in &specs {
        let key = spec.id.clone();
        let mut inside: Vec<String> = Vec::new();
        for p in parts {
            if home.get(&p.reference) == Some(&key) {
                inside.push(p.reference.clone());
            }
        }
        let inside_set: HashSet<String> = inside.iter().cloned().collect();
        let mut here: Vec<(String, i64)> = Vec::new();
        for r in &inside {
            for pin in &part_at(parts, &by_ref, r).pins {
                if let Some(n) = &pin.net {
                    if n.is_empty() {
                        continue;
                    }
                    let mut found = false;
                    for entry in here.iter_mut() {
                        if entry.0 == *n {
                            entry.1 += 1;
                            found = true;
                        }
                    }
                    if !found {
                        here.push((n.clone(), 1));
                    }
                }
            }
        }
        let count_here = |net: &str| -> i64 {
            for (n, c) in &here {
                if n.as_str() == net {
                    return *c;
                }
            }
            0
        };
        let mut named = flags.clone();
        for n in texts_in(spec.raw.get("wire")) {
            named.remove(&n);
        }
        for n in texts_in(spec.raw.get("flag")) {
            named.insert(n);
        }
        let mut block = Block::new(sheet.width, &key, spec.name.clone(), fill(&spec.does)?, named);
        for r in &inside {
            let Some(at) = spec_part(spec, r) else {
                continue;
            };
            let Value::List(at) = at else {
                return Err(format!("the place of {} in the hints is not a list", r));
            };
            if at.len() < 2 {
                return Err(format!("the place of {} in the hints has no x and y", r));
            }
            let x = number_of(&at[0], "an x")?;
            let y = number_of(&at[1], "a y")?;
            let mut rot = 0;
            let mut mirror = false;
            let mut side: Option<String> = None;
            let empty = Value::Object(Vec::new());
            let mut boxed = &empty;
            for word in place_words(&at[2..])? {
                match word {
                    PlaceWord::Box(b) => boxed = b,
                    PlaceWord::Turn(n) => rot = n,
                    PlaceWord::Mirror => mirror = true,
                    PlaceWord::Side(s) => side = Some(s),
                }
            }
            let part = part_at(parts, &by_ref, r);
            let s = make(ty, part, boxed)?.moved(x, y, rot, mirror);
            let two = s.pins.len() == 2 && s.bounds[2] - s.bounds[0] < 4.0;
            let side = match side {
                Some(s) if !s.is_empty() => s,
                _ => String::from(side_for(rot, &part.sym, two)),
            };
            block.add(ty, s, nets_of(part), &part.shown, &side);
        }
        if let Some(Value::Object(ports)) = spec.raw.get("ports") {
            for (net, list) in ports {
                if count_here(net) == 0 {
                    continue;
                }
                let Value::List(list) = list else {
                    return Err(format!("the ports of {} in the hints are not a list", net));
                };
                for port in list {
                    let Some(Value::Text(way)) = nth(port, 2) else {
                        return Err(format!("a port of {} in the hints has no way", net));
                    };
                    let way = match way.as_str() {
                        "l" => (-1, 0),
                        "r" => (1, 0),
                        "u" => (0, -1),
                        "d" => (0, 1),
                        _ => return Err(format!("a port of {} in the hints has the way {}", net, way)),
                    };
                    let (Some(px), Some(py_)) = (nth(port, 0), nth(port, 1)) else {
                        return Err(format!("a port of {} in the hints has no place", net));
                    };
                    let x = whole_of(px, "a port's x")?;
                    let y = whole_of(py_, "a port's y")?;
                    block.tags.push(Tag::new(facts, net, x as f64, y as f64, way, true));
                }
            }
        }
        if let Some(Value::Object(via)) = spec.raw.get("via") {
            for (net, list) in via {
                let mut points = Vec::new();
                if let Value::List(list) = list {
                    for p in list {
                        let (Some(a), Some(b)) = (nth(p, 0), nth(p, 1)) else {
                            return Err(format!("a point of the way of {} in the hints is not x and y", net));
                        };
                        points.push((whole_of(a, "a way's x")?, whole_of(b, "a way's y")?));
                    }
                }
                let mut found = false;
                for entry in block.via.iter_mut() {
                    if entry.0 == *net {
                        entry.1 = points.clone();
                        found = true;
                    }
                }
                if !found {
                    block.via.push((net.clone(), points));
                }
            }
        }
        let mut lowest = 4.0;
        let mut first = true;
        for b in block.solid(ty) {
            if first || b[3] > lowest {
                lowest = b[3];
            }
            first = false;
        }
        if 4.0 > lowest {
            lowest = 4.0;
        }
        block.bounds = [0, 0, sheet.width, py::trunc(lowest) + 8];
        let mut new: Vec<String> = Vec::new();
        for r in &inside {
            if spec_part(spec, r).is_none() {
                new.push(r.clone());
            }
        }
        // Names at pins come first, so that no wire runs where a name has to stand.
        let name_pins = |block: &mut Block| -> Result<(), Fault> {
            let mut done: HashSet<Point> = HashSet::new();
            let mut told: HashSet<String> = HashSet::new();
            for t in &block.tags {
                done.insert(t.point());
                if t.port {
                    told.insert(t.net.clone());
                }
            }
            for p in block.pins() {
                let Some(net) = &p.net else {
                    continue;
                };
                if net.is_empty() || done.contains(&(p.x, p.y)) {
                    continue;
                }
                let goes = joined(net).iter().any(|r| !inside_set.contains(r));
                if !block.wires_here(net) || (count_here(net) < 2 && !told.contains(net) && goes) {
                    block.tag_pin(facts, net, p.x, p.y, (p.dx, p.dy), false);
                }
            }
            Ok(())
        };
        name_pins(&mut block)?;
        block.best_route(ty, 6)?;
        new.sort_by(|a, b| {
            let ka = (-(part_at(parts, &by_ref, a).pins.len() as i64), order_of[a]);
            let kb = (-(part_at(parts, &by_ref, b).pins.len() as i64), order_of[b]);
            ka.cmp(&kb)
        });
        for r in &new {
            place_auto(facts, &mut block, part_at(parts, &by_ref, r))?;
            let mut most = 0.0;
            let mut first = true;
            for b in block.solid(ty) {
                if first || b[3] > most {
                    most = b[3];
                }
                first = false;
            }
            block.bounds[3] = py::trunc(most) + 8;
            name_pins(&mut block)?;
            block.best_route(ty, 2)?;
        }
        if !new.is_empty() {
            block.best_route(ty, 6)?;
        }
        // A net that goes on in another block has to say so here.
        let mut nets_here: Vec<String> = Vec::new();
        for (n, _) in &here {
            nets_here.push(n.clone());
        }
        nets_here.sort();
        for net in &nets_here {
            let goes = joined(net).iter().any(|r| !inside_set.contains(r));
            let tagged = block.tags.iter().any(|t| t.net == *net);
            if goes && !tagged {
                if let Some((_, x, y, way)) = block.find_spot(facts, net)? {
                    block.tags.push(Tag::new(facts, net, x as f64, y as f64, way, true));
                    block.best_route(ty, 6)?;
                }
            }
        }
        // Where no way was found, the net's name stands at the pin, and the wires find their way round the name.
        let mut round = 0;
        while round < 4 {
            let told: HashSet<(String, Point)> = block.tags.iter().map(|t| (t.net.clone(), t.point())).collect();
            let alone = block.alone.clone();
            for (net, (x, y)) in &alone {
                let mut ends: Vec<At> = Vec::new();
                for p in block.pins() {
                    let same_net = match &p.net {
                        Some(n) => n == net,
                        None => false,
                    };
                    if same_net {
                        ends.push(p);
                    }
                }
                let mut at_here: Vec<At> = Vec::new();
                for p in &ends {
                    if (p.x, p.y) == (*x, *y) {
                        at_here.push(p.clone());
                    }
                }
                if !at_here.is_empty() && !told.contains(&(net.clone(), (*x, *y))) {
                    block.tag_pin(facts, net, *x, *y, (at_here[0].dx, at_here[0].dy), false);
                }
                let elsewhere = block.tags.iter().any(|t| t.net == *net && t.point() != (*x, *y));
                if !elsewhere {
                    let mut rest: Vec<At> = Vec::new();
                    for p in &ends {
                        if (p.x, p.y) != (*x, *y) {
                            rest.push(p.clone());
                        }
                    }
                    if !rest.is_empty() {
                        block.tag_pin(facts, net, rest[0].x, rest[0].y, (rest[0].dx, rest[0].dy), false);
                    }
                }
            }
            let now: HashSet<(String, Point)> = block.tags.iter().map(|t| (t.net.clone(), t.point())).collect();
            if told == now {
                break;
            }
            block.best_route(ty, 6)?;
            round += 1;
        }
        blocks.push(finish(facts, &block, &joined, &inside_set));
    }
    Ok(blocks)
}

fn r3(v: f64) -> Value {
    Value::Float(py::round_to(v + 0.0, 3))
}

/// Moves the block's drawing under its heading and writes it out as plain lists.
fn finish<J: Fn(&str) -> Vec<String>>(facts: &Facts, block: &Block, joined: &J, inside: &HashSet<String>) -> Value {
    let ty = &facts.ty;
    let sheet = &facts.sheet;
    let mut boxes = block.solid(ty);
    for (p, _) in &block.used.cells {
        let (x, y) = (p.0 as f64, p.1 as f64);
        boxes.push([x, y, x, y]);
    }
    let pins = block.pins();
    for p in &pins {
        let (x, y) = (p.x as f64, p.y as f64);
        boxes.push([x, y, x, y]);
    }
    let mut x0 = boxes[0][0];
    let mut y0 = boxes[0][1];
    let mut x1 = boxes[0][2];
    let mut y1 = boxes[0][3];
    for b in &boxes[1..] {
        x0 = lesser(x0, b[0]);
        y0 = lesser(y0, b[1]);
        x1 = max2(x1, b[2]);
        y1 = max2(y1, b[3]);
    }
    let pad = 1.6;
    let width = max2(x1 - x0 + 2.0 * pad, 30.0);
    let says = wrap(ty, &block.says, sheet.says, width - 2.0 * pad);
    let middle = if says.is_empty() { 0.0 } else { 0.7 + (says.len() as f64) * sheet.says * 1.4 };
    let head = pad + sheet.head + middle + 1.2;
    let dx = (width - (x1 - x0)) / 2.0 - x0;
    let dy = head - y0;
    let points = |ps: &[(f64, f64)]| -> Vec<Value> {
        let mut out = Vec::new();
        for p in ps {
            out.push(r3(p.0 + dx));
            out.push(r3(p.1 + dy));
        }
        out
    };
    let mut made = Vec::new();
    for s in &block.symbols {
        let mut ops = Vec::new();
        for op in &s.ops {
            match op {
                Op::Line(ps) | Op::Fill(ps) => {
                    let kind = if let Op::Line(_) = op { "l" } else { "f" };
                    let mut item = vec![py::text(kind)];
                    item.append(&mut points(ps));
                    ops.push(Value::List(item));
                }
                Op::Circle(cx, cy, r) => {
                    ops.push(Value::List(vec![py::text("c"), r3(cx + dx), r3(cy + dy), Value::Float(*r)]));
                }
                Op::Rect(a, b, c, d) => {
                    ops.push(Value::List(vec![py::text("r"), r3(a + dx), r3(b + dy), r3(c + dx), r3(d + dy)]));
                }
            }
        }
        let mut words = Vec::new();
        for w in &s.words {
            words.push(Value::List(vec![r3(w.x + dx), r3(w.y + dy), w.size.clone(), py::text(&w.anchor), py::text(&w.said), py::text(&w.class)]));
        }
        let mut spots = Vec::new();
        for (n, p) in &s.pins {
            let net = match s.net_of(n) {
                Some(t) => Value::Text(t),
                None => Value::Null,
            };
            spots.push(Value::List(vec![py::text(n), net, r3(p.x + dx), r3(p.y + dy), py::int(p.dx), py::int(p.dy)]));
        }
        made.push(pyjson::object(vec![
            ("ref", py::text(&s.reference)),
            ("box", Value::List(points(&[(s.bounds[0], s.bounds[1]), (s.bounds[2], s.bounds[3])]))),
            ("ops", Value::List(ops)),
            ("texts", Value::List(words)),
            ("pins", Value::List(spots)),
        ]));
    }
    // Each wired net: its straight runs, each once from its first point, and a dot where three or more meet.
    let mut cells: Vec<&(Point, Vec<(String, u8)>)> = block.used.cells.iter().collect();
    cells.sort_by(|a, b| a.0.cmp(&b.0));
    let mut wires: Vec<(String, Vec<Value>, Vec<Value>)> = Vec::new();
    for (p, nets) in cells {
        let (x, y) = *p;
        for (net, ways) in nets {
            let k = match wires.iter().position(|w| w.0 == *net) {
                Some(k) => k,
                None => {
                    wires.push((net.clone(), Vec::new(), Vec::new()));
                    wires.len() - 1
                }
            };
            let mut pin_here = 0;
            for q in &pins {
                if (q.x, q.y) == (x, y) {
                    pin_here += 1;
                }
            }
            for t in &block.tags {
                if t.x == x as f64 && t.y == y as f64 {
                    pin_here += 1;
                }
            }
            if count_ways(*ways) + pin_here >= 3 {
                wires[k].2.push(Value::List(vec![r3(x as f64 + dx), r3(y as f64 + dy)]));
            }
            for (d, back) in [(0usize, 2usize), (1, 3)] {
                if ways & (1 << d) != 0 && ways & (1 << back) == 0 {
                    let (ux, uy) = WAYS[d];
                    let (mut ex, mut ey) = (x, y);
                    while block.used.ways((ex, ey), net) & (1 << d) != 0 {
                        ex += ux;
                        ey += uy;
                    }
                    wires[k].1.push(Value::List(points(&[(x as f64, y as f64), (ex as f64, ey as f64)])));
                }
            }
        }
    }
    wires.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut wired = Vec::new();
    for (net, lines, dots) in wires {
        wired.push(pyjson::object(vec![("net", py::text(&net)), ("lines", Value::List(lines)), ("dots", Value::List(dots))]));
    }
    let mut tags = Vec::new();
    for t in &block.tags {
        let goes = joined(&t.net).iter().any(|r| !inside.contains(r));
        tags.push(pyjson::object(vec![
            ("net", py::text(&t.net)),
            ("at", Value::List(points(&[(t.x, t.y)]))),
            ("way", Value::List(vec![py::int(t.way.0), py::int(t.way.1)])),
            ("box", Value::List(points(&[(t.bounds[0], t.bounds[1]), (t.bounds[2], t.bounds[3])]))),
            ("ground", Value::Bool(t.ground)),
            ("goes", Value::Bool(goes)),
        ]));
    }
    pyjson::object(vec![
        ("id", py::text(&block.key)),
        ("name", block.name.clone()),
        ("says", py::texts(&says)),
        ("w", r3(width)),
        ("h", r3(y1 + dy + pad)),
        ("head", r3(head)),
        ("symbols", Value::List(made)),
        ("wires", Value::List(wired)),
        ("tags", Value::List(tags)),
    ])
}

/// Pins, for symbols that the test reads.
pub fn pin_of(s: &Symbol, name: &str) -> Option<Pin> {
    for (n, p) in &s.pins {
        if n.as_str() == name {
            return Some(*p);
        }
    }
    None
}
