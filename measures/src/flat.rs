//! Whether a graph lies flat (can be drawn with no two joins crossing), and how many joins stand in the way.
//!
//! The test is Demoucron, Malgrange and Pertuiset's: draw a ring, then again and again find a piece not yet drawn and a
//! face that touches everything it hangs from, and draw one way through the piece there. A piece with no such face means
//! that the graph can't lie flat. It runs on each block (a part of the graph that no single point holds together),
//! after points with two joins are taken out, since they change nothing.

use layout::Dice;

/// How many random orders of joining `jumps` tries.
pub const ORDERS: usize = 12;

pub struct Graph {
    pub points: usize,
    /// Each join once, and none from a point to itself.
    pub edges: Vec<(usize, usize)>,
}

/// The least number of joins to leave out so that the rest lies flat: at least `least`, at most `most`.
pub struct Jumps {
    pub least: usize,
    pub most: usize,
}

fn filled<T: Clone>(count: usize, value: T) -> Vec<T> {
    let mut all = Vec::new();
    let mut i = 0;
    while i < count {
        all.push(value.clone());
        i += 1;
    }
    all
}

/// The root of a point in a forest of joined points.
fn root(up: &mut Vec<usize>, mut at: usize) -> usize {
    while up[at] != at {
        up[at] = up[up[at]];
        at = up[at];
    }
    at
}

fn alone(points: usize) -> Vec<usize> {
    let mut up = Vec::new();
    let mut i = 0;
    while i < points {
        up.push(i);
        i += 1;
    }
    up
}

impl Graph {
    fn near(&self) -> Vec<Vec<usize>> {
        let mut near = filled(self.points, Vec::new());
        for (a, b) in &self.edges {
            near[*a].push(*b);
            near[*b].push(*a);
        }
        near
    }

    /// How many pieces the graph falls into. A point with no join is a piece.
    pub fn pieces(&self) -> usize {
        let mut up = alone(self.points);
        let mut pieces = self.points;
        for (a, b) in &self.edges {
            let (a, b) = (root(&mut up, *a), root(&mut up, *b));
            if a != b {
                up[a] = b;
                pieces -= 1;
            }
        }
        pieces
    }

    /// The blocks, each as its joins: Tarjan's walk, with its own stack.
    pub fn blocks(&self) -> Vec<Vec<(usize, usize)>> {
        let near = self.near();
        let mut order = filled(self.points, 0usize);
        let mut low = filled(self.points, 0usize);
        let mut clock = 0;
        let mut found = Vec::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut start = 0;
        while start < self.points {
            if order[start] == 0 {
                clock += 1;
                order[start] = clock;
                low[start] = clock;
                // Each entry: the point, the point it was reached from, and which neighbour is next.
                let mut walk: Vec<(usize, usize, usize)> = Vec::new();
                walk.push((start, self.points, 0));
                while !walk.is_empty() {
                    let top = walk.len() - 1;
                    let (at, from, next) = walk[top];
                    if next < near[at].len() {
                        walk[top].2 = next + 1;
                        let to = near[at][next];
                        if to == from {
                            continue;
                        }
                        if order[to] == 0 {
                            open.push((at, to));
                            clock += 1;
                            order[to] = clock;
                            low[to] = clock;
                            walk.push((to, at, 0));
                        } else if order[to] < order[at] {
                            open.push((at, to));
                            if order[to] < low[at] {
                                low[at] = order[to];
                            }
                        }
                    } else {
                        walk.pop();
                        if from < self.points {
                            if low[at] < low[from] {
                                low[from] = low[at];
                            }
                            if low[at] >= order[from] {
                                let mut block = Vec::new();
                                while let Some(edge) = open.pop() {
                                    block.push(edge);
                                    if edge.0 == from && edge.1 == at {
                                        break;
                                    }
                                }
                                found.push(block);
                            }
                        }
                    }
                }
            }
            start += 1;
        }
        found
    }

    /// Whether it can be drawn with no two joins crossing.
    pub fn flat(&self) -> bool {
        for block in self.blocks() {
            if !lies(&Small::of(&block)) {
                return false;
            }
        }
        true
    }
}

/// A block after every point with one or two joins is taken out: its points numbered from 0, and who is near whom.
struct Small {
    near: Vec<Vec<usize>>,
    edges: usize,
}

impl Small {
    fn of(block: &Vec<(usize, usize)>) -> Small {
        let mut names: Vec<usize> = Vec::new();
        for (a, b) in block {
            names.push(*a);
            names.push(*b);
        }
        names.sort();
        names.dedup();
        let at = |name: usize| -> usize {
            let (mut low, mut high) = (0, names.len());
            while low < high {
                let middle = (low + high) / 2;
                if names[middle] < name {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
            low
        };
        let mut near: Vec<Vec<usize>> = filled(names.len(), Vec::new());
        for (a, b) in block {
            let (a, b) = (at(*a), at(*b));
            near[a].push(b);
            near[b].push(a);
        }
        // Take out points with two joins or fewer until none is left. Where the two neighbours are joined already, the
        // way through the point lies beside that join.
        let mut todo = alone(near.len());
        while let Some(point) = todo.pop() {
            let joins = near[point].len();
            if joins == 0 || joins > 2 {
                continue;
            }
            let ends = near[point].clone();
            near[point].clear();
            for end in &ends {
                near[*end].retain(|other| *other != point);
                todo.push(*end);
            }
            if joins == 2 && !near[ends[0]].contains(&ends[1]) {
                near[ends[0]].push(ends[1]);
                near[ends[1]].push(ends[0]);
            }
        }
        let mut kept: Vec<usize> = Vec::new();
        let mut number = filled(near.len(), 0usize);
        let mut i = 0;
        while i < near.len() {
            if !near[i].is_empty() {
                number[i] = kept.len();
                kept.push(i);
            }
            i += 1;
        }
        let mut packed = Vec::new();
        let mut edges = 0;
        for point in &kept {
            let mut row = Vec::new();
            for other in &near[*point] {
                row.push(number[*other]);
                edges += 1;
            }
            packed.push(row);
        }
        Small { near: packed, edges: edges / 2 }
    }

    /// Euler's bound: a flat graph of n points, n at least 3, has at most 3n - 6 joins.
    fn over(&self) -> usize {
        let points = self.near.len();
        if points < 3 { 0 } else { self.edges.saturating_sub(3 * points - 6) }
    }
}

/// A piece not yet drawn: the drawn points that it hangs from, and its own points (none for a single join).
struct Piece {
    holds: Vec<usize>,
    own: Vec<usize>,
}

fn ring(near: &Vec<Vec<usize>>) -> Vec<usize> {
    // Walk on, never straight back, until a point comes up again. Each point has three joins or more.
    let mut seen = filled(near.len(), near.len());
    let mut way: Vec<usize> = Vec::new();
    let (mut from, mut at) = (near.len(), 0);
    while seen[at] == near.len() {
        seen[at] = way.len();
        way.push(at);
        let mut to = near[at][0];
        if to == from {
            to = near[at][1];
        }
        from = at;
        at = to;
    }
    way.split_off(seen[at])
}

fn lies(small: &Small) -> bool {
    let near = &small.near;
    let count = near.len();
    if count < 5 {
        return true;
    }
    if small.over() > 0 {
        return false;
    }
    let mut drawn = filled(count, false);
    let mut done = filled(count * count, false);
    let first = ring(near);
    let mut i = 0;
    while i < first.len() {
        let (a, b) = (first[i], first[(i + 1) % first.len()]);
        drawn[a] = true;
        done[a * count + b] = true;
        done[b * count + a] = true;
        i += 1;
    }
    let mut left = small.edges - first.len();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    faces.push(first.clone());
    faces.push(first);
    while left > 0 {
        let mut chosen: Option<(Piece, usize)> = None;
        for piece in undrawn(near, &drawn, &done) {
            let mut fits = 0;
            let mut face = 0;
            let mut k = 0;
            while k < faces.len() {
                if piece.holds.iter().all(|point| faces[k].contains(point)) {
                    fits += 1;
                    face = k;
                }
                k += 1;
            }
            if fits == 0 {
                return false;
            }
            if fits == 1 {
                chosen = Some((piece, face));
                break;
            }
            if chosen.is_none() {
                chosen = Some((piece, face));
            }
        }
        let Some((piece, face)) = chosen else {
            return true;
        };
        let way = through(near, &piece);
        let mut i = 0;
        while i + 1 < way.len() {
            let (a, b) = (way[i], way[i + 1]);
            done[a * count + b] = true;
            done[b * count + a] = true;
            drawn[a] = true;
            drawn[b] = true;
            left -= 1;
            i += 1;
        }
        let old = faces.swap_remove(face);
        let (one, two) = split(&old, &way);
        faces.push(one);
        faces.push(two);
    }
    true
}

fn undrawn(near: &Vec<Vec<usize>>, drawn: &Vec<bool>, done: &Vec<bool>) -> Vec<Piece> {
    let count = near.len();
    let mut pieces = Vec::new();
    let mut seen = drawn.clone();
    let mut at = 0;
    while at < count {
        if drawn[at] {
            for to in &near[at] {
                if *to > at && drawn[*to] && !done[at * count + *to] {
                    let mut holds = Vec::new();
                    holds.push(at);
                    holds.push(*to);
                    pieces.push(Piece { holds, own: Vec::new() });
                }
            }
        } else if !seen[at] {
            let mut holds: Vec<usize> = Vec::new();
            let mut own = Vec::new();
            own.push(at);
            seen[at] = true;
            let mut next = 0;
            while next < own.len() {
                let point = own[next];
                next += 1;
                for to in &near[point] {
                    if drawn[*to] {
                        if !holds.contains(to) {
                            holds.push(*to);
                        }
                    } else if !seen[*to] {
                        seen[*to] = true;
                        own.push(*to);
                    }
                }
            }
            pieces.push(Piece { holds, own });
        }
        at += 1;
    }
    pieces
}

/// A way through a piece from the first point it hangs from to another.
fn through(near: &Vec<Vec<usize>>, piece: &Piece) -> Vec<usize> {
    let start = piece.holds[0];
    if piece.own.is_empty() {
        return piece.holds.clone();
    }
    let none = near.len();
    let mut from = filled(near.len(), none);
    let mut queue = Vec::new();
    queue.push(start);
    let mut next = 0;
    let mut end = none;
    while next < queue.len() && end == none {
        let at = queue[next];
        next += 1;
        for to in &near[at] {
            if *to != start && from[*to] == none {
                if piece.own.contains(to) {
                    from[*to] = at;
                    queue.push(*to);
                } else if at != start && piece.holds.contains(to) {
                    from[*to] = at;
                    end = *to;
                    break;
                }
            }
        }
    }
    let mut way = Vec::new();
    way.push(end);
    while way[way.len() - 1] != start {
        way.push(from[way[way.len() - 1]]);
    }
    way.reverse();
    way
}

/// The two faces that a way across a face makes of it. The way's ends are points of the face.
fn split(face: &Vec<usize>, way: &Vec<usize>) -> (Vec<usize>, Vec<usize>) {
    let (a, b) = (way[0], way[way.len() - 1]);
    let mut start = 0;
    while face[start] != a {
        start += 1;
    }
    let (mut one, mut two) = (Vec::new(), Vec::new());
    let mut past = false;
    let mut i = 0;
    while i < face.len() {
        let point = face[(start + i) % face.len()];
        if point == b {
            past = true;
            one.push(point);
        }
        if past {
            two.push(point);
        } else {
            one.push(point);
        }
        i += 1;
    }
    two.push(a);
    let mut i = 1;
    while i + 1 < way.len() {
        one.push(way[way.len() - 1 - i]);
        two.push(way[i]);
        i += 1;
    }
    (one, two)
}

fn shuffle<T>(items: &mut Vec<T>, dice: &mut Dice) {
    let mut left = items.len();
    while left > 1 {
        let other = dice.below(left);
        left -= 1;
        items.swap(left, other);
    }
}

/// How many joins must be left out, as a range. The graph's joins must run between two sorts of point, as a part-net
/// graph's do.
///
/// From below, for each block: 1 if it isn't flat; e - (2n - 4), since a face of such a graph has at least four sides;
/// and Euler's e - (3n - 6) once the points with two joins are taken out. From above: join in a random order, and leave
/// out each join that would spoil it.
pub fn jumps(graph: &Graph, seed: u64) -> Jumps {
    let mut dice = Dice::new(seed);
    let mut all = Jumps { least: 0, most: 0 };
    for block in graph.blocks() {
        let small = Small::of(&block);
        if lies(&small) {
            continue;
        }
        let mut names: Vec<usize> = Vec::new();
        for (a, b) in &block {
            names.push(*a);
            names.push(*b);
        }
        names.sort();
        names.dedup();
        let mut least = (block.len() + 4).saturating_sub(2 * names.len());
        if small.over() > least {
            least = small.over();
        }
        if least == 0 {
            least = 1;
        }
        let mut most = block.len();
        let mut order = block.clone();
        let mut tries = 0;
        while tries < ORDERS && most > least {
            shuffle(&mut order, &mut dice);
            let out = left_out(graph.points, &order, most);
            if out < most {
                most = out;
            }
            tries += 1;
        }
        all.least += least;
        all.most += most;
    }
    all
}

/// How many joins are left out when they are taken in this order. It gives up at `enough`.
fn left_out(points: usize, order: &Vec<(usize, usize)>, enough: usize) -> usize {
    let mut up = alone(points);
    let mut kept = Graph { points, edges: Vec::new() };
    let mut later = Vec::new();
    for edge in order {
        // A join between two pieces never makes a crossing, so those go in first.
        let (a, b) = (root(&mut up, edge.0), root(&mut up, edge.1));
        if a != b {
            up[a] = b;
            kept.edges.push(*edge);
        } else {
            later.push(*edge);
        }
    }
    let mut out = 0;
    for edge in later {
        kept.edges.push(edge);
        if !kept.flat() {
            kept.edges.pop();
            out += 1;
            if out >= enough {
                break;
            }
        }
    }
    out
}
