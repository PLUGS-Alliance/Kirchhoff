//! Finds a place for each part, by trying small moves and keeping most of those that help.

use crate::{larger, smaller, Area, Dice};
use board::{spacing, Kind};

/// Pads of one part that are near each other in voltage.
#[derive(Clone)]
pub struct Group {
    pub area: Area,
    pub kind: Kind,
    /// What its nets stand on, or 0.
    pub stand: usize,
    /// Its net, if all of its pads are on one, or `usize::MAX`.
    pub net: usize,
    /// How much room its copper needs past its pads.
    pub room: f64,
}

#[derive(Clone)]
pub struct Block {
    pub body: Area,
    pub groups: Vec<Group>,
    /// Each pad's net and middle.
    pub pads: Vec<(usize, f64, f64)>,
    /// 1 if the part belongs at the left edge, 2 for the right one, and 0 for anywhere.
    pub edge: u8,
}

#[derive(Clone, Copy)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub turns: usize,
}

pub struct Task {
    pub width: f64,
    pub height: f64,
    pub blocks: Vec<Block>,
    /// How much a millimetre of each net counts.
    pub weights: Vec<f64>,
    /// Whether a net has to stay on the front, so that it can't cross another such net.
    pub flat: Vec<bool>,
    /// Each net's kind, what it stands on, and half the width of its copper.
    pub nets: Vec<(Kind, usize, f64)>,
    pub moves: usize,
}

struct Turned {
    body: Area,
    whole: Area,
    /// Round all of its groups, without the body.
    copper: Area,
    groups: Vec<Group>,
    /// Its nets, each with its pads.
    pads: Vec<(usize, Vec<(f64, f64)>)>,
}

/// How far a kind's copper stays from the edge.
fn margin(kind: Kind) -> f64 {
    board::edge(kind) as f64 / 1.0e6
}

fn turned(block: &Block) -> Vec<Turned> {
    let mut all = Vec::new();
    let mut turns = 0;
    while turns < 4 {
        let body = block.body.turned(turns);
        let mut whole = body;
        let mut copper = NOTHING;
        let mut groups = Vec::new();
        for group in &block.groups {
            let area = group.area.turned(turns);
            whole = whole.around(&area);
            copper = copper.around(&area);
            groups.push(Group { area, ..group.clone() });
        }
        let mut pads: Vec<(usize, Vec<(f64, f64)>)> = Vec::new();
        for (net, x, y) in &block.pads {
            let point = Area { x0: *x, y0: *y, x1: *x, y1: *y }.turned(turns);
            match pads.iter_mut().find(|p| p.0 == *net) {
                Some(p) => p.1.push((point.x0, point.y0)),
                None => pads.push((*net, vec![(point.x0, point.y0)])),
            }
        }
        all.push(Turned { body, whole, copper, groups, pads });
        turns += 1;
    }
    all
}

/// Round nothing at all.
const NOTHING: Area = Area { x0: f64::MAX, y0: f64::MAX, x1: -f64::MAX, y1: -f64::MAX };

/// The farthest that any two kinds have to keep apart, and the room that copper needs.
const REACH: f64 = 12.0;
/// Between two bodies.
const ELBOW: f64 = 0.8;

struct Board<'a> {
    task: &'a Task,
    parts: Vec<Vec<Turned>>,
    /// For each net, the parts on it, each with the net's place among the part's own.
    on: Vec<Vec<(usize, usize)>>,
    nets: Vec<Vec<usize>>,
    /// The nets that have to stay on the front.
    flat: Vec<usize>,
    /// From this distance on, two parts can't be in each other's way: a row for each part.
    apart: Vec<f64>,
    /// The most room that a net's lines need from a part's pads: a row for each net.
    most: Vec<f64>,
}

/// How far apart the pads of two groups have to be.
fn least(p: &Group, q: &Group) -> f64 {
    if p.net == q.net && p.net != usize::MAX {
        0.3
    } else {
        let near = p.stand != 0 && p.stand == q.stand;
        spacing(near, p.kind, q.kind) as f64 / 1.0e6 + larger(p.room, q.room)
    }
}

/// How far apart two boxes are along the board's sides. It is never more than the gap between any two boxes inside them.
fn between(a: &Area, b: &Area) -> f64 {
    larger(larger(b.x0 - a.x1, a.x0 - b.x1), larger(b.y0 - a.y1, a.y0 - b.y1))
}

/// What is worked out once and stays right until a part moves. NAN and `u32::MAX` stand for what isn't known.
struct Known {
    /// A row for each part: how badly it and each other part stand in each other's way.
    clash: Vec<f64>,
    long: Vec<f64>,
    /// A row for each part: how badly its pads stand in the way of each net.
    jammed: Vec<f64>,
    /// A row for each net: how often it crosses each other net.
    crossed: Vec<u32>,
}

impl Known {
    fn new(parts: usize, nets: usize) -> Known {
        Known { clash: vec![f64::NAN; parts * parts], long: vec![f64::NAN; nets], jammed: vec![f64::NAN; parts * nets], crossed: vec![u32::MAX; nets * nets] }
    }

    /// Forgets all that rests on where this part stands.
    fn forget(&mut self, i: usize, own: &Vec<usize>) {
        let nets = self.long.len();
        let parts = self.jammed.len() / nets;
        let mut j = 0;
        while j < parts {
            self.clash[i * parts + j] = f64::NAN;
            self.clash[j * parts + i] = f64::NAN;
            j += 1;
        }
        let mut net = 0;
        while net < nets {
            self.jammed[i * nets + net] = f64::NAN;
            net += 1;
        }
        for &net in own {
            self.long[net] = f64::NAN;
            let mut j = 0;
            while j < parts {
                self.jammed[j * nets + net] = f64::NAN;
                j += 1;
            }
            let mut other = 0;
            while other < nets {
                self.crossed[net * nets + other] = u32::MAX;
                self.crossed[other * nets + net] = u32::MAX;
                other += 1;
            }
        }
    }
}

impl Board<'_> {
    /// How badly two parts stand in each other's way, in millimetres.
    fn clash(&self, i: usize, a: &Spot, j: usize, b: &Spot) -> f64 {
        let (one, two) = (&self.parts[i][a.turns], &self.parts[j][b.turns]);
        let far = larger(
            larger(two.whole.x0 + b.x - one.whole.x1 - a.x, one.whole.x0 + a.x - two.whole.x1 - b.x),
            larger(two.whole.y0 + b.y - one.whole.y1 - a.y, one.whole.y0 + a.y - two.whole.y1 - b.y),
        );
        let reach = self.apart[i * self.parts.len() + j];
        if far > REACH || far >= reach {
            return 0.0;
        }
        let copper = two.copper.moved(b.x, b.y);
        let mut sum = 0.0;
        let gap = one.body.moved(a.x, a.y).gap(&two.body.moved(b.x, b.y));
        if gap < ELBOW {
            sum += 2.0 * (ELBOW - gap);
        }
        for p in &one.groups {
            let here = p.area.moved(a.x, a.y);
            // No pad lies under a body.
            let under = here.gap(&two.body.moved(b.x, b.y));
            if under < 0.2 {
                sum += 0.2 - under;
            }
            if between(&here, &copper) >= reach {
                continue;
            }
            for q in &two.groups {
                let least = least(p, q);
                let gap = here.gap(&q.area.moved(b.x, b.y));
                if gap < least {
                    sum += least - gap;
                }
            }
        }
        for q in &two.groups {
            let under = q.area.moved(b.x, b.y).gap(&one.body.moved(a.x, a.y));
            if under < 0.2 {
                sum += 0.2 - under;
            }
        }
        sum
    }

    fn outside(&self, i: usize, a: &Spot) -> f64 {
        let one = &self.parts[i][a.turns];
        let mut sum = 0.0;
        for (area, off) in [(&one.body, 0.3), (&one.whole, 0.3)] {
            sum += larger(0.0, off - area.x0 - a.x) + larger(0.0, off - area.y0 - a.y);
            sum += larger(0.0, area.x1 + a.x - self.task.width + off) + larger(0.0, area.y1 + a.y - self.task.height + off);
        }
        for group in &one.groups {
            let off = margin(group.kind) + 0.3;
            let area = group.area.moved(a.x, a.y);
            sum += larger(0.0, off - area.x0) + larger(0.0, off - area.y0);
            sum += larger(0.0, area.x1 - self.task.width + off) + larger(0.0, area.y1 - self.task.height + off);
        }
        // A terminal has its body at the edge.
        match self.task.blocks[i].edge {
            1 => sum += larger(0.0, one.body.x0 + a.x - 1.0),
            2 => sum += larger(0.0, self.task.width - 1.0 - one.body.x1 - a.x),
            _ => {}
        }
        sum
    }

    /// Half the way round each net's pads.
    fn length(&self, net: usize, spots: &Vec<Spot>) -> f64 {
        let mut area: Option<Area> = None;
        for &(i, which) in &self.on[net] {
            let spot = &spots[i];
            for (x, y) in &self.parts[i][spot.turns].pads[which].1 {
                let (x, y) = (x + spot.x, y + spot.y);
                let point = Area { x0: x, y0: y, x1: x, y1: y };
                area = match area {
                    None => Some(point),
                    Some(old) => Some(old.around(&point)),
                };
            }
        }
        match area {
            Some(area) => (area.x1 - area.x0 + area.y1 - area.y0) * self.task.weights[net],
            None => 0.0,
        }
    }

    /// What depends on one part's place: its nets, and whom it is in the way of.
    fn share(&self, i: usize, spots: &Vec<Spot>, strict: f64) -> f64 {
        let mut sum = 0.0;
        for &net in &self.nets[i] {
            sum += self.length(net, spots);
        }
        let mut clash = self.outside(i, &spots[i]);
        let mut j = 0;
        while j < spots.len() {
            if j != i {
                clash += self.clash(i, &spots[i], j, &spots[j]);
            }
            j += 1;
        }
        sum + strict * clash
    }

    /// The same as `share`, where the parts stand now.
    fn share_now(&self, i: usize, spots: &Vec<Spot>, strict: f64, known: &mut Known) -> f64 {
        let mut sum = 0.0;
        for &net in &self.nets[i] {
            if known.long[net].is_nan() {
                known.long[net] = self.length(net, spots);
            }
            sum += known.long[net];
        }
        let mut clash = self.outside(i, &spots[i]);
        let count = spots.len();
        let mut j = 0;
        while j < count {
            if j != i {
                let mut one = known.clash[i * count + j];
                if one.is_nan() {
                    one = self.clash(i, &spots[i], j, &spots[j]);
                    known.clash[i * count + j] = one;
                }
                clash += one;
            }
            j += 1;
        }
        sum + strict * clash
    }
}

/// A straight line between two pads of a net.
type Line = (f64, f64, f64, f64);

/// A net's lines and the box round them.
struct Drawn {
    lines: Vec<Line>,
    area: Area,
}

fn side(a: &Line, x: f64, y: f64) -> f64 {
    (a.2 - a.0) * (y - a.1) - (a.3 - a.1) * (x - a.0)
}

fn cross(a: &Line, b: &Line) -> bool {
    side(a, b.0, b.1) * side(a, b.2, b.3) < 0.0 && side(b, a.0, a.1) * side(b, a.2, a.3) < 0.0
}

/// The square of how far a point is from a line.
fn off(line: &Line, x: f64, y: f64) -> f64 {
    let (dx, dy) = (line.2 - line.0, line.3 - line.1);
    let long = dx * dx + dy * dy;
    let along = if long > 0.0 { ((x - line.0) * dx + (y - line.1) * dy) / long } else { 0.0 };
    let along = smaller(larger(along, 0.0), 1.0);
    let (ex, ey) = (line.0 + along * dx - x, line.1 + along * dy - y);
    ex * ex + ey * ey
}

/// By how much a box stands in the way of a line that needs `room` on each side.
fn jam(line: &Line, area: &Area, room: f64) -> f64 {
    if smaller(line.0, line.2) - area.x1 > room || area.x0 - larger(line.0, line.2) > room
        || smaller(line.1, line.3) - area.y1 > room || area.y0 - larger(line.1, line.3) > room
    {
        return 0.0;
    }
    let end = |x: f64, y: f64| {
        let (dx, dy) = (larger(larger(area.x0 - x, x - area.x1), 0.0), larger(larger(area.y0 - y, y - area.y1), 0.0));
        dx * dx + dy * dy
    };
    // The root of the least square is the least root.
    let mut near = smaller(end(line.0, line.1), end(line.2, line.3));
    for (x, y) in [(area.x0, area.y0), (area.x1, area.y0), (area.x0, area.y1), (area.x1, area.y1)] {
        near = smaller(near, off(line, x, y));
    }
    if cross(line, &(area.x0, area.y0, area.x1, area.y1)) || cross(line, &(area.x0, area.y1, area.x1, area.y0)) {
        near = 0.0;
    }
    larger(room - near.sqrt(), 0.0)
}

fn crossings(a: &Drawn, b: &Drawn) -> u32 {
    let mut count = 0;
    for p in &a.lines {
        for q in &b.lines {
            if cross(p, q) {
                count += 1;
            }
        }
    }
    count
}

impl Board<'_> {
    /// The shortest lines that join a net's pads.
    fn lines(&self, net: usize, spots: &Vec<Spot>) -> Drawn {
        let mut points: Vec<(f64, f64)> = Vec::new();
        for &(i, which) in &self.on[net] {
            let spot = &spots[i];
            for (x, y) in &self.parts[i][spot.turns].pads[which].1 {
                points.push((x + spot.x, y + spot.y));
            }
        }
        let mut lines = Vec::new();
        let mut near: Vec<(f64, usize)> = Vec::new();
        for _ in &points {
            near.push((f64::MAX, 0));
        }
        let mut at = 0;
        let mut done = 1;
        while done < points.len() {
            near[at].0 = -1.0;
            let mut best = (f64::MAX, 0);
            let mut k = 0;
            while k < points.len() {
                if near[k].0 >= 0.0 {
                    let (dx, dy) = (points[k].0 - points[at].0, points[k].1 - points[at].1);
                    let away = dx * dx + dy * dy;
                    if away < near[k].0 {
                        near[k] = (away, at);
                    }
                    if near[k].0 < best.0 {
                        best = (near[k].0, k);
                    }
                }
                k += 1;
            }
            let from = near[best.1].1;
            lines.push((points[from].0, points[from].1, points[best.1].0, points[best.1].1));
            at = best.1;
            done += 1;
        }
        let mut area = NOTHING;
        for line in &lines {
            let across = Area { x0: smaller(line.0, line.2), y0: smaller(line.1, line.3), x1: larger(line.0, line.2), y1: larger(line.1, line.3) };
            area = area.around(&across);
        }
        Drawn { lines, area }
    }

    /// By how much one part's pads stand in the way of a wide net's lines, in millimetres.
    fn jammed(&self, i: usize, spot: &Spot, net: usize, drawn: &Drawn) -> f64 {
        let (kind, stand, half) = self.task.nets[net];
        let part = &self.parts[i][spot.turns];
        // `jam` finds nothing for a line that is farther than this from a pad, so nothing is left out here that would count.
        if between(&part.copper.moved(spot.x, spot.y), &drawn.area) > self.most[net * self.parts.len() + i] {
            return 0.0;
        }
        let mut sum = 0.0;
        for group in &part.groups {
            if group.net == net {
                continue;
            }
            let area = group.area.moved(spot.x, spot.y);
            let room = half + spacing(stand != 0 && stand == group.stand, kind, group.kind) as f64 / 1.0e6;
            if between(&area, &drawn.area) > room {
                continue;
            }
            for line in &drawn.lines {
                sum += jam(line, &area, room);
            }
        }
        sum
    }

    /// How often one part's wide nets cross the others, and how badly pads stand in their way, with the new lines of its own.
    fn tangle(&self, i: usize, spots: &Vec<Spot>, lines: &Vec<Drawn>) -> (f64, Vec<(usize, Drawn)>) {
        let mut mine: Vec<(usize, Drawn)> = Vec::new();
        for &net in &self.nets[i] {
            if self.task.flat[net] {
                mine.push((net, self.lines(net, spots)));
            }
        }
        let (mut count, mut tight) = (0, 0.0);
        for &net in &self.flat {
            if !self.nets[i].contains(&net) {
                tight += self.jammed(i, &spots[i], net, &lines[net]);
                for (_, new) in &mine {
                    count += crossings(new, &lines[net]);
                }
            }
        }
        for (net, new) in &mine {
            let mut j = 0;
            while j < spots.len() {
                tight += self.jammed(j, &spots[j], *net, new);
                j += 1;
            }
        }
        let mut a = 0;
        while a < mine.len() {
            let mut b = 0;
            while b < a {
                count += crossings(&mine[a].1, &mine[b].1);
                b += 1;
            }
            a += 1;
        }
        (count as f64 + 0.15 * tight, mine)
    }

    /// The same count as `tangle`, where the parts stand now. `lines` are always those of where they stand.
    fn tangle_now(&self, i: usize, spots: &Vec<Spot>, lines: &Vec<Drawn>, known: &mut Known) -> f64 {
        let nets = lines.len();
        let (mut count, mut tight) = (0, 0.0);
        let mut jammed = |j: usize, net: usize| {
            let mut one = known.jammed[j * nets + net];
            if one.is_nan() {
                one = self.jammed(j, &spots[j], net, &lines[net]);
                known.jammed[j * nets + net] = one;
            }
            one
        };
        for &net in &self.flat {
            if !self.nets[i].contains(&net) {
                tight += jammed(i, net);
            }
        }
        for &net in &self.nets[i] {
            if self.task.flat[net] {
                let mut j = 0;
                while j < spots.len() {
                    tight += jammed(j, net);
                    j += 1;
                }
            }
        }
        let mut a = 0;
        while a < self.nets[i].len() {
            let one = self.nets[i][a];
            if self.task.flat[one] {
                for &other in &self.flat {
                    // Two nets of the part are counted once, by the one that comes later.
                    if self.nets[i][a..].contains(&other) {
                        continue;
                    }
                    let mut times = known.crossed[one * nets + other];
                    if times == u32::MAX {
                        times = crossings(&lines[one], &lines[other]);
                        known.crossed[one * nets + other] = times;
                    }
                    count += times;
                }
            }
            a += 1;
        }
        count as f64 + 0.15 * tight
    }
}

pub struct Placed {
    /// How often the wide nets cross each other, as straight lines.
    pub crossed: usize,
    pub spots: Vec<Spot>,
    /// The weighted length of the nets, in millimetres.
    pub length: f64,
    /// By how much parts stand in each other's way, in millimetres.
    pub clash: f64,
    /// By how much pads stand in the way of the wide nets' lines, in millimetres.
    pub tight: f64,
}

/// Places every part. The seed decides the run.
pub fn place(task: &Task, seed: u64) -> Placed {
    let mut dice = Dice::new(seed);
    let mut parts = Vec::new();
    let mut on: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut nets: Vec<Vec<usize>> = Vec::new();
    for _ in &task.weights {
        on.push(Vec::new());
    }
    let mut spots = Vec::new();
    let mut i = 0;
    for block in &task.blocks {
        parts.push(turned(block));
        let mut mine = Vec::new();
        // The panel's side starts on the left and the mains on the right. What has both starts in between.
        let (mut low, mut high) = (0, 0);
        for group in &block.groups {
            match group.kind {
                Kind::Low | Kind::Swing | Kind::Battery => low += 1,
                _ => high += 1,
            }
        }
        for (net, _, _) in &block.pads {
            if !mine.contains(net) {
                on[*net].push((i, mine.len()));
                mine.push(*net);
            }
        }
        nets.push(mine);
        let x = if low > 0 && high > 0 { 0.5 } else if low > 0 { 0.25 } else { 0.75 };
        let mut spot = Spot {
            x: task.width * (x + 0.2 * (dice.share() - 0.5)),
            y: task.height * (0.1 + 0.8 * dice.share()),
            turns: dice.below(4),
        };
        if block.edge == 1 {
            spot.x = -parts[i][spot.turns].body.x0 + 0.5;
        }
        if block.edge == 2 {
            spot.x = task.width - 0.5 - parts[i][spot.turns].body.x1;
        }
        spots.push(spot);
        i += 1;
    }
    let count = spots.len();
    let mut board = Board { task, parts, on, nets, flat: Vec::new(), apart: Vec::new(), most: Vec::new() };
    for one in &task.blocks {
        for two in &task.blocks {
            let mut reach = ELBOW;
            for p in &one.groups {
                for q in &two.groups {
                    reach = larger(reach, least(p, q));
                }
            }
            board.apart.push(reach);
        }
    }
    let mut net = 0;
    while net < task.weights.len() {
        if task.flat[net] {
            board.flat.push(net);
        }
        let (kind, stand, half) = task.nets[net];
        for block in &task.blocks {
            let mut most = 0.0;
            for group in &block.groups {
                most = larger(most, half + spacing(stand != 0 && stand == group.stand, kind, group.kind) as f64 / 1.0e6);
            }
            board.most.push(most);
        }
        net += 1;
    }
    let mut known = Known::new(count, task.weights.len());
    let mut lines: Vec<Drawn> = Vec::new();
    let mut net = 0;
    while net < task.weights.len() {
        lines.push(if task.flat[net] { board.lines(net, &spots) } else { Drawn { lines: Vec::new(), area: NOTHING } });
        net += 1;
    }
    let (hot, cold): (f64, f64) = (60.0, 0.02);
    let mut k = 0;
    while k < task.moves {
        let done = k as f64 / task.moves as f64;
        let heat = hot * (cold / hot).powf(done);
        let strict = 1.0 + 24.0 * done;
        let reach = larger(0.4, task.width * 0.5 * (1.0 - done) * (1.0 - done));
        let i = dice.below(count);
        let old = spots[i];
        let kind = dice.share();
        if kind < 0.15 && task.blocks[i].edge == 0 {
            // Two parts change places.
            let j = dice.below(count);
            if j != i && task.blocks[j].edge == 0 {
                let other = spots[j];
                let dear = 4.0 + 16.0 * done;
                let before = board.share_now(i, &spots, strict, &mut known) + board.share_now(j, &spots, strict, &mut known)
                    + dear * (board.tangle_now(i, &spots, &lines, &mut known) + board.tangle_now(j, &spots, &lines, &mut known));
                spots[i].x = other.x;
                spots[i].y = other.y;
                spots[j].x = old.x;
                spots[j].y = old.y;
                // The lines of both are drawn anew, each with the other's in place.
                let mut kept: Vec<(usize, Drawn)> = Vec::new();
                for &net in &board.nets[i] {
                    if task.flat[net] {
                        kept.push((net, std::mem::replace(&mut lines[net], board.lines(net, &spots))));
                    }
                }
                for &net in &board.nets[j] {
                    if task.flat[net] && !board.nets[i].contains(&net) {
                        kept.push((net, std::mem::replace(&mut lines[net], board.lines(net, &spots))));
                    }
                }
                let after = board.share(i, &spots, strict) + board.share(j, &spots, strict)
                    + dear * (board.tangle(i, &spots, &lines).0 + board.tangle(j, &spots, &lines).0);
                if after > before && dice.share() >= ((before - after) / heat).exp() {
                    spots[i] = old;
                    spots[j] = other;
                    for (net, old) in kept {
                        lines[net] = old;
                    }
                } else {
                    known.forget(i, &board.nets[i]);
                    known.forget(j, &board.nets[j]);
                }
            }
            k += 1;
            continue;
        }
        let dear = 4.0 + 16.0 * done;
        let before = board.share_now(i, &spots, strict, &mut known) + dear * board.tangle_now(i, &spots, &lines, &mut known);
        let mut new = old;
        if kind < 0.3 {
            new.turns = (old.turns + 1 + dice.below(3)) % 4;
        } else {
            new.x += reach * (2.0 * dice.share() - 1.0);
            new.y += reach * (2.0 * dice.share() - 1.0);
        }
        if task.blocks[i].edge == 1 {
            new.x = 0.5 - board.parts[i][new.turns].body.x0;
        }
        if task.blocks[i].edge == 2 {
            new.x = task.width - 0.5 - board.parts[i][new.turns].body.x1;
        }
        new.x = smaller(larger(new.x, 0.0), task.width);
        new.y = smaller(larger(new.y, 0.0), task.height);
        // Every part stands on a grid of 0.1 mm.
        new.x = ((new.x * 10.0) as i64) as f64 / 10.0;
        new.y = ((new.y * 10.0) as i64) as f64 / 10.0;
        spots[i] = new;
        let (tangled, mine) = board.tangle(i, &spots, &lines);
        let after = board.share(i, &spots, strict) + dear * tangled;
        if after > before && dice.share() >= ((before - after) / heat).exp() {
            spots[i] = old;
        } else {
            for (net, new) in mine {
                lines[net] = new;
            }
            known.forget(i, &board.nets[i]);
        }
        k += 1;
    }
    let (mut length, mut clash) = (0.0, 0.0);
    let mut net = 0;
    while net < task.weights.len() {
        length += board.length(net, &spots);
        net += 1;
    }
    let mut i = 0;
    while i < count {
        clash += board.outside(i, &spots[i]);
        let mut j = 0;
        while j < i {
            clash += board.clash(i, &spots[i], j, &spots[j]);
            j += 1;
        }
        i += 1;
    }
    let mut crossed: usize = 0;
    let mut a = 0;
    while a < lines.len() {
        let mut b = 0;
        while b < a {
            crossed += crossings(&lines[a], &lines[b]) as usize;
            b += 1;
        }
        a += 1;
    }
    let mut tight = 0.0;
    let mut net = 0;
    while net < lines.len() {
        let mut i = 0;
        while task.flat[net] && i < count {
            tight += board.jammed(i, &spots[i], net, &lines[net]);
            i += 1;
        }
        net += 1;
    }
    Placed { crossed, spots, length, clash, tight }
}
