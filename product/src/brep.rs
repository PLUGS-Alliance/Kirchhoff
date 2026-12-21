//! Solids that a machine shop can make, as their boundaries: faces on planes and cylinders, bounded by lines and
//! circles. Every solid here is 2.5D, as a three-axis mill makes it: outlines drawn round in plan, each standing from one
//! height to another, filled by the even-odd rule, and round holes bored sideways through its walls. The coordinates
//! are a shop's: X and Y in plan, Z up, in millimetres.
//!
//! `step` writes a solid as ISO 10303-21 under AP214, with true planes, cylinders, lines and circles, for CAM to read.
//! Before it writes, it checks that the boundary is closed: every edge is used by two faces, once each way.

use crate::pack::fixed;

const PI: f64 = std::f64::consts::PI;
/// Lengths closer than this are the same point: 10 nm, far below any shop's tolerance.
const SAME: f64 = 1.0e-5;
/// How far to one side of a boundary a point is taken, to ask which side is solid.
const ASIDE: f64 = 1.0e-3;

/// A piece of an outline in plan: a straight line from `a` to `b`, or an arc about `c` of radius `r`, anticlockwise
/// from `a` to `b`, less than a full turn.
#[derive(Clone, Copy)]
pub struct Seg {
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub arc: bool,
    pub c: (f64, f64),
    pub r: f64,
}

pub fn line(a: (f64, f64), b: (f64, f64)) -> Seg {
    Seg { a, b, arc: false, c: (0.0, 0.0), r: 0.0 }
}

pub fn arc(c: (f64, f64), r: f64, a: (f64, f64), b: (f64, f64)) -> Seg {
    Seg { a, b, arc: true, c, r }
}

/// An outline, anticlockwise seen from above, standing from `z0` up to `z1`.
#[derive(Clone)]
pub struct Prism {
    pub name: String,
    pub segs: Vec<Seg>,
    pub z0: f64,
    pub z1: f64,
}

/// A round hole bored level through a wall: `at` is its middle on the wall's outside face, `out` the way out of the
/// wall, and `r` its radius.
#[derive(Clone)]
pub struct Bore {
    pub name: String,
    pub at: (f64, f64, f64),
    pub out: (f64, f64),
    pub r: f64,
}

pub struct Body {
    pub name: String,
    pub prisms: Vec<Prism>,
    pub bores: Vec<Bore>,
}

/// A rectangle with its corners rounded to `r`, anticlockwise.
pub fn rounded(x0: f64, y0: f64, x1: f64, y1: f64, r: f64) -> Vec<Seg> {
    if r <= 0.0 {
        return vec![line((x0, y0), (x1, y0)), line((x1, y0), (x1, y1)), line((x1, y1), (x0, y1)), line((x0, y1), (x0, y0))];
    }
    vec![
        line((x0 + r, y0), (x1 - r, y0)),
        arc((x1 - r, y0 + r), r, (x1 - r, y0), (x1, y0 + r)),
        line((x1, y0 + r), (x1, y1 - r)),
        arc((x1 - r, y1 - r), r, (x1, y1 - r), (x1 - r, y1)),
        line((x1 - r, y1), (x0 + r, y1)),
        arc((x0 + r, y1 - r), r, (x0 + r, y1), (x0, y1 - r)),
        line((x0, y1 - r), (x0, y0 + r)),
        arc((x0 + r, y0 + r), r, (x0, y0 + r), (x0 + r, y0)),
    ]
}

/// A circle, as two halves, anticlockwise.
pub fn circle(c: (f64, f64), r: f64) -> Vec<Seg> {
    vec![arc(c, r, (c.0 + r, c.1), (c.0 - r, c.1)), arc(c, r, (c.0 - r, c.1), (c.0 + r, c.1))]
}

fn unique(mut v: Vec<f64>) -> Vec<f64> {
    let mut k = 1;
    while k < v.len() {
        let mut j = k;
        while j > 0 && v[j - 1] > v[j] {
            let t = v[j - 1];
            v[j - 1] = v[j];
            v[j] = t;
            j -= 1;
        }
        k += 1;
    }
    let mut out: Vec<f64> = Vec::new();
    for x in &v {
        if out.is_empty() || *x - out[out.len() - 1] > SAME {
            out.push(*x);
        }
    }
    out
}

/// The outlines of the union of rectangles (x0, y0, x1, y1), each anticlockwise: the outside of each piece, and the
/// inside of each hole in a piece. Pieces that touch only at a corner are an error: no mill leaves an edge that thin.
pub fn union(rects: &Vec<(f64, f64, f64, f64)>) -> Result<Vec<Vec<Seg>>, String> {
    if rects.is_empty() {
        return Ok(Vec::new());
    }
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for r in rects {
        xs.push(r.0);
        xs.push(r.2);
        ys.push(r.1);
        ys.push(r.3);
    }
    let xs = unique(xs);
    let ys = unique(ys);
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    let mut full = vec![false; nx * ny];
    let mut i = 0;
    while i < nx {
        let mut j = 0;
        while j < ny {
            let (mx, my) = ((xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0);
            full[j * nx + i] = rects.iter().any(|r| r.0 < mx && mx < r.2 && r.1 < my && my < r.3);
            j += 1;
        }
        i += 1;
    }
    // Each side of a filled cell that has no filled cell beyond it, going with the filled cell on its left.
    let vx = nx + 1;
    let mut from: Vec<Vec<usize>> = vec![Vec::new(); vx * (ny + 1)];
    let mut edges: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < nx {
        let mut j = 0;
        while j < ny {
            if full[j * nx + i] {
                let corner = |a: usize, b: usize| b * vx + a;
                let mut sides = Vec::new();
                if j == 0 || !full[(j - 1) * nx + i] {
                    sides.push((corner(i, j), corner(i + 1, j)));
                }
                if i + 1 == nx || !full[j * nx + i + 1] {
                    sides.push((corner(i + 1, j), corner(i + 1, j + 1)));
                }
                if j + 1 == ny || !full[(j + 1) * nx + i] {
                    sides.push((corner(i + 1, j + 1), corner(i, j + 1)));
                }
                if i == 0 || !full[j * nx + i - 1] {
                    sides.push((corner(i, j + 1), corner(i, j)));
                }
                for s in &sides {
                    from[s.0].push(edges.len());
                    edges.push(*s);
                }
            }
            j += 1;
        }
        i += 1;
    }
    let at = |v: usize| (xs[v % vx], ys[v / vx]);
    let mut used = vec![false; edges.len()];
    let mut loops = Vec::new();
    let mut k = 0;
    while k < edges.len() {
        if used[k] {
            k += 1;
            continue;
        }
        let mut corners: Vec<usize> = Vec::new();
        let mut e = k;
        while !used[e] {
            used[e] = true;
            corners.push(edges[e].0);
            let next = &from[edges[e].1];
            if next.len() != 1 {
                let (x, y) = at(edges[e].1);
                return Err(format!("two pieces of a union of rectangles touch only at the corner ({}, {})", fixed(x, 3), fixed(y, 3)));
            }
            e = next[0];
        }
        // Leave out the corners where the outline goes straight on.
        let n = corners.len();
        let mut kept = Vec::new();
        let mut m = 0;
        while m < n {
            let (p0, p1, p2) = (at(corners[(m + n - 1) % n]), at(corners[m]), at(corners[(m + 1) % n]));
            let turn = (p1.0 - p0.0) * (p2.1 - p1.1) - (p1.1 - p0.1) * (p2.0 - p1.0);
            if turn.abs() > SAME * SAME {
                kept.push(p1);
            }
            m += 1;
        }
        let mut segs = Vec::new();
        let mut m = 0;
        while m < kept.len() {
            segs.push(line(kept[m], kept[(m + 1) % kept.len()]));
            m += 1;
        }
        // A hole comes out clockwise: turn it round, so that every outline goes anticlockwise.
        if area(&segs) < 0.0 {
            segs = reversed(&segs);
        }
        loops.push(segs);
        k += 1;
    }
    Ok(loops)
}

/// The same outline of straight pieces gone round the other way.
fn reversed(segs: &Vec<Seg>) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut k = segs.len();
    while k > 0 {
        k -= 1;
        out.push(line(segs[k].b, segs[k].a));
    }
    out
}

fn angle(c: (f64, f64), q: (f64, f64)) -> f64 {
    let t = (q.1 - c.1).atan2(q.0 - c.0);
    if t < 0.0 { t + 2.0 * PI } else { t }
}

/// How far an arc turns from `a` to `b`, anticlockwise, more than nothing and at most a full turn.
fn sweep(s: &Seg) -> f64 {
    let mut t = angle(s.c, s.b) - angle(s.c, s.a);
    while t <= 1.0e-12 {
        t += 2.0 * PI;
    }
    t
}

/// The middle of a piece, and the way it goes there.
fn middle(s: &Seg) -> ((f64, f64), (f64, f64)) {
    if s.arc {
        let t = angle(s.c, s.a) + sweep(s) / 2.0;
        ((s.c.0 + s.r * t.cos(), s.c.1 + s.r * t.sin()), (-t.sin(), t.cos()))
    } else {
        let (dx, dy) = (s.b.0 - s.a.0, s.b.1 - s.a.1);
        let l = (dx * dx + dy * dy).sqrt();
        (((s.a.0 + s.b.0) / 2.0, (s.a.1 + s.b.1) / 2.0), (dx / l, dy / l))
    }
}

/// A point just to the left of a piece's middle, and one just to its right.
fn sides(s: &Seg) -> ((f64, f64), (f64, f64)) {
    let (m, d) = middle(s);
    ((m.0 - d.1 * ASIDE, m.1 + d.0 * ASIDE), (m.0 + d.1 * ASIDE, m.1 - d.0 * ASIDE))
}

/// The area inside an outline: more than nothing when it goes anticlockwise.
pub fn area(segs: &Vec<Seg>) -> f64 {
    let mut a = 0.0;
    for s in segs {
        a += (s.a.0 * s.b.1 - s.b.0 * s.a.1) / 2.0;
        if s.arc {
            let t = sweep(s);
            a += s.r * s.r / 2.0 * (t - t.sin());
        }
    }
    a
}

/// Whether a point lies inside an outline: the times a ray from it towards +X crosses the outline, odd or even.
pub fn inside(segs: &Vec<Seg>, q: (f64, f64)) -> bool {
    // A tiny tilt keeps the ray off every corner the outlines here have.
    let y = q.1 + 1.234567e-7;
    let mut odd = false;
    for s in segs {
        if s.arc {
            let dy = y - s.c.1;
            if dy.abs() < s.r {
                let dx = (s.r * s.r - dy * dy).sqrt();
                let (a0, t) = (angle(s.c, s.a), sweep(s));
                for x in vec![s.c.0 - dx, s.c.0 + dx] {
                    if x > q.0 {
                        let mut u = angle(s.c, (x, y)) - a0;
                        while u < 0.0 {
                            u += 2.0 * PI;
                        }
                        if u < t {
                            odd = !odd;
                        }
                    }
                }
            }
        } else if (s.a.1 > y) != (s.b.1 > y) {
            let x = s.a.0 + (y - s.a.1) / (s.b.1 - s.a.1) * (s.b.0 - s.a.0);
            if x > q.0 {
                odd = !odd;
            }
        }
    }
    odd
}

/// Points along a piece, for the distance between outlines: an arc as many short lines.
fn polyline(s: &Seg) -> Vec<(f64, f64)> {
    if !s.arc {
        return vec![s.a, s.b];
    }
    let t = sweep(s);
    let n = 2 + (t / (2.0 * PI) * 96.0) as usize;
    let a0 = angle(s.c, s.a);
    let mut out = Vec::new();
    let mut k = 0;
    while k <= n {
        let u = a0 + t * k as f64 / n as f64;
        out.push((s.c.0 + s.r * u.cos(), s.c.1 + s.r * u.sin()));
        k += 1;
    }
    out
}

fn point_to_line(q: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let mut t = if l2 > 0.0 { ((q.0 - a.0) * dx + (q.1 - a.1) * dy) / l2 } else { 0.0 };
    if t < 0.0 {
        t = 0.0;
    }
    if t > 1.0 {
        t = 1.0;
    }
    let (px, py) = (a.0 + t * dx - q.0, a.1 + t * dy - q.1);
    (px * px + py * py).sqrt()
}

fn crosses(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let side = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0))
}

/// The least distance between two outlines, nothing where they cross.
fn apart(p: &Vec<Seg>, q: &Vec<Seg>) -> f64 {
    let mut least = f64::MAX;
    let mut pp: Vec<Vec<(f64, f64)>> = Vec::new();
    for s in p {
        pp.push(polyline(s));
    }
    let mut qq: Vec<Vec<(f64, f64)>> = Vec::new();
    for s in q {
        qq.push(polyline(s));
    }
    for a in &pp {
        for b in &qq {
            let mut i = 0;
            while i + 1 < a.len() {
                let mut j = 0;
                while j + 1 < b.len() {
                    if crosses(a[i], a[i + 1], b[j], b[j + 1]) {
                        return 0.0;
                    }
                    let d = less(less(point_to_line(a[i], b[j], b[j + 1]), point_to_line(a[i + 1], b[j], b[j + 1])), less(point_to_line(b[j], a[i], a[i + 1]), point_to_line(b[j + 1], a[i], a[i + 1])));
                    if d < least {
                        least = d;
                    }
                    j += 1;
                }
                i += 1;
            }
        }
    }
    least
}

fn less(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn bounds(segs: &Vec<Seg>) -> (f64, f64, f64, f64) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, -f64::MAX, -f64::MAX);
    for s in segs {
        let pts = if s.arc { vec![(s.c.0 - s.r, s.c.1 - s.r), (s.c.0 + s.r, s.c.1 + s.r)] } else { vec![s.a, s.b] };
        for q in &pts {
            x0 = less(x0, q.0);
            y0 = less(y0, q.1);
            x1 = if q.0 > x1 { q.0 } else { x1 };
            y1 = if q.1 > y1 { q.1 } else { y1 };
        }
    }
    (x0, y0, x1, y1)
}

/// Whether a point is in the solid just below height `z` (`above` false) or just above it.
fn solid(body: &Body, q: (f64, f64), z: f64, above: bool) -> bool {
    let mut odd = false;
    for pr in &body.prisms {
        let on = if above { pr.z0 <= z + SAME && pr.z1 > z + SAME } else { pr.z0 < z - SAME && pr.z1 >= z - SAME };
        if on && inside(&pr.segs, q) {
            odd = !odd;
        }
    }
    odd
}

/// The heights where some outline starts or stops, from the lowest.
fn levels(body: &Body) -> Vec<f64> {
    let mut zs = Vec::new();
    for pr in &body.prisms {
        zs.push(pr.z0);
        zs.push(pr.z1);
    }
    unique(zs)
}

/// Splits each straight piece of an outline where a corner of another outline of the body lies on it, so that where two
/// stacked outlines share a side, they share it piece for piece. Runs of straight pieces in line are joined first.
fn tidy(body: &mut Body) {
    let mut corners: Vec<(f64, f64)> = Vec::new();
    for pr in &body.prisms {
        for s in &pr.segs {
            corners.push(s.a);
        }
    }
    let mut k = 0;
    while k < body.prisms.len() {
        let mut out = Vec::new();
        for s in &body.prisms[k].segs {
            if s.arc {
                out.push(*s);
                continue;
            }
            let (dx, dy) = (s.b.0 - s.a.0, s.b.1 - s.a.1);
            let l2 = dx * dx + dy * dy;
            let mut cuts: Vec<f64> = Vec::new();
            for q in &corners {
                let t = ((q.0 - s.a.0) * dx + (q.1 - s.a.1) * dy) / l2;
                let off = ((q.0 - s.a.0) * dy - (q.1 - s.a.1) * dx).abs() / l2.sqrt();
                if off < SAME && t * l2.sqrt() > SAME && (1.0 - t) * l2.sqrt() > SAME {
                    cuts.push(t);
                }
            }
            let cuts = unique(cuts);
            let mut last = s.a;
            for t in &cuts {
                let q = (s.a.0 + t * dx, s.a.1 + t * dy);
                out.push(line(last, q));
                last = q;
            }
            out.push(line(last, s.b));
        }
        body.prisms[k].segs = out;
        k += 1;
    }
}

/// A key for a point or an edge, in steps of 10 nm.
fn q(v: f64) -> i64 {
    (v / SAME).round() as i64
}

/// The file being written: one line for each entity, numbered from 1.
struct Out {
    lines: Vec<String>,
    keys: Vec<Vec<(Vec<i64>, usize)>>,
}

impl Out {
    fn add(&mut self, text: String) -> usize {
        self.lines.push(text);
        self.lines.len()
    }

    fn find(&self, key: &Vec<i64>) -> Option<usize> {
        let b = bucket(key);
        for (k, id) in &self.keys[b] {
            if k == key {
                return Some(*id);
            }
        }
        None
    }

    fn keep(&mut self, key: Vec<i64>, id: usize) {
        let b = bucket(&key);
        self.keys[b].push((key, id));
    }

    fn point(&mut self, x: f64, y: f64, z: f64) -> usize {
        self.add(format!("CARTESIAN_POINT('',({},{},{}))", fixed(x, 6), fixed(y, 6), fixed(z, 6)))
    }

    fn direction(&mut self, x: f64, y: f64, z: f64) -> usize {
        self.add(format!("DIRECTION('',({},{},{}))", fixed(x, 9), fixed(y, 9), fixed(z, 9)))
    }

    fn place(&mut self, at: (f64, f64, f64), axis: (f64, f64, f64), refer: (f64, f64, f64)) -> usize {
        let p = self.point(at.0, at.1, at.2);
        let a = self.direction(axis.0, axis.1, axis.2);
        let r = self.direction(refer.0, refer.1, refer.2);
        self.add(format!("AXIS2_PLACEMENT_3D('',#{},#{},#{})", p, a, r))
    }

    fn vertex(&mut self, x: f64, y: f64, z: f64) -> usize {
        let key = vec![0, q(x), q(y), q(z)];
        if let Some(id) = self.find(&key) {
            return id;
        }
        let p = self.point(x, y, z);
        let id = self.add(format!("VERTEX_POINT('',#{})", p));
        self.keep(key, id);
        id
    }

    /// A straight edge from `a` to `b`, made once: the second time it is asked for, from either end, the same one.
    fn straight(&mut self, a: (f64, f64, f64), b: (f64, f64, f64)) -> (usize, bool) {
        let ka = (q(a.0), q(a.1), q(a.2));
        let kb = (q(b.0), q(b.1), q(b.2));
        let (lo, hi, forward) = if ka < kb { (a, b, true) } else { (b, a, false) };
        let key = vec![1, q(lo.0), q(lo.1), q(lo.2), q(hi.0), q(hi.1), q(hi.2)];
        if let Some(id) = self.find(&key) {
            return (id, forward);
        }
        let v0 = self.vertex(lo.0, lo.1, lo.2);
        let v1 = self.vertex(hi.0, hi.1, hi.2);
        let (dx, dy, dz) = (hi.0 - lo.0, hi.1 - lo.1, hi.2 - lo.2);
        let l = (dx * dx + dy * dy + dz * dz).sqrt();
        let p = self.point(lo.0, lo.1, lo.2);
        let d = self.direction(dx / l, dy / l, dz / l);
        let v = self.add(format!("VECTOR('',#{},{})", d, fixed(l, 6)));
        let c = self.add(format!("LINE('',#{},#{})", p, v));
        let id = self.add(format!("EDGE_CURVE('',#{},#{},#{},.T.)", v0, v1, c));
        self.keep(key, id);
        (id, forward)
    }

    /// An arc about `centre`, turning about `axis` from `a` to `b` the right-handed way, made once.
    fn round(&mut self, centre: (f64, f64, f64), axis: (f64, f64, f64), refer: (f64, f64, f64), r: f64, a: (f64, f64, f64), b: (f64, f64, f64)) -> usize {
        let key = vec![2, q(centre.0), q(centre.1), q(centre.2), q(axis.0), q(axis.1), q(axis.2), q(a.0), q(a.1), q(a.2), q(b.0), q(b.1), q(b.2)];
        if let Some(id) = self.find(&key) {
            return id;
        }
        let v0 = self.vertex(a.0, a.1, a.2);
        let v1 = self.vertex(b.0, b.1, b.2);
        let pl = self.place(centre, axis, refer);
        let c = self.add(format!("CIRCLE('',#{},{})", pl, fixed(r, 6)));
        let id = self.add(format!("EDGE_CURVE('',#{},#{},#{},.T.)", v0, v1, c));
        self.keep(key, id);
        id
    }
}

fn bucket(key: &Vec<i64>) -> usize {
    let mut h: u64 = 7;
    for v in key {
        h = (h * 31 + ((*v as u64) & 0xffffff)) % 1000003;
    }
    (h % 4096) as usize
}

/// A face: its surface, whether the face looks the way the surface's normal does, and its loops, the outer one first.
struct Face {
    surface: usize,
    same: bool,
    loops: Vec<Vec<(usize, bool)>>,
}

/// The edge of a piece of an outline at height `z`, gone along in the outline's way (`along`) or back.
fn flat(out: &mut Out, s: &Seg, z: f64, along: bool) -> (usize, bool) {
    if s.arc {
        let e = out.round((s.c.0, s.c.1, z), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0), s.r, (s.a.0, s.a.1, z), (s.b.0, s.b.1, z));
        (e, along)
    } else {
        let (e, f) = out.straight((s.a.0, s.a.1, z), (s.b.0, s.b.1, z));
        (e, if along { f } else { !f })
    }
}

/// The upright edge at a corner of an outline, from `z0` up to `z1` (`up`) or down.
fn upright(out: &mut Out, at: (f64, f64), z0: f64, z1: f64, up: bool) -> (usize, bool) {
    let (e, f) = out.straight((at.0, at.1, z0), (at.0, at.1, z1));
    (e, if up { f } else { !f })
}

/// What a solid comes to: its volume in cubic millimetres, and its faces.
pub struct Made {
    pub text: String,
    pub volume: f64,
    pub faces: usize,
}

/// The volume of a body, worked out from its outlines: for each layer between two heights, the area inside its
/// outlines by the even-odd rule, less the bores.
pub fn volume(body: &Body) -> f64 {
    let zs = levels(body);
    let mut v = 0.0;
    let mut k = 0;
    while k + 1 < zs.len() {
        let (z0, z1) = (zs[k], zs[k + 1]);
        let zm = (z0 + z1) / 2.0;
        let mut on: Vec<usize> = Vec::new();
        let mut j = 0;
        while j < body.prisms.len() {
            if body.prisms[j].z0 < zm && zm < body.prisms[j].z1 {
                on.push(j);
            }
            j += 1;
        }
        for i in &on {
            let pr = &body.prisms[*i];
            // How many other outlines of the layer hold this one.
            let mut depth = 0;
            for o in &on {
                if *o != *i && inside(&body.prisms[*o].segs, pr.segs[0].a) {
                    depth += 1;
                }
            }
            let a = area(&pr.segs).abs();
            v += if depth % 2 == 0 { a } else { -a } * (z1 - z0);
        }
        k += 1;
    }
    for b in &body.bores {
        if let Some((_, _, long)) = walls_of(body, b) {
            v -= PI * b.r * b.r * long;
        }
    }
    v
}

/// The two faces of the wall that a bore goes through: the prism and piece of its outside face and of its inside face,
/// and the wall's thickness along the bore.
fn walls_of(body: &Body, b: &Bore) -> Option<((usize, usize), (usize, usize), f64)> {
    let mut outer: Option<(usize, usize)> = None;
    let mut inner: Option<((usize, usize), f64)> = None;
    let mut k = 0;
    while k < body.prisms.len() {
        let pr = &body.prisms[k];
        if b.at.2 - b.r < pr.z0 + SAME || b.at.2 + b.r > pr.z1 - SAME {
            k += 1;
            continue;
        }
        let mut j = 0;
        while j < pr.segs.len() {
            let s = &pr.segs[j];
            if !s.arc {
                let (m, d) = middle(s);
                // A face square to the bore, with the bore's whole circle on it.
                if (d.0 * b.out.0 + d.1 * b.out.1).abs() < 1.0e-9 {
                    let back = (m.0 - b.at.0) * b.out.0 + (m.1 - b.at.1) * b.out.1;
                    let along = (b.at.0 - s.a.0) * d.0 + (b.at.1 - s.a.1) * d.1;
                    let l = ((s.b.0 - s.a.0) * (s.b.0 - s.a.0) + (s.b.1 - s.a.1) * (s.b.1 - s.a.1)).sqrt();
                    if along > b.r + SAME && along < l - b.r - SAME {
                        if back.abs() < SAME {
                            outer = Some((k, j));
                        } else if back < 0.0 {
                            let deep = -back;
                            let nearer = match inner {
                                Some((_, d0)) => deep < d0,
                                None => true,
                            };
                            if nearer {
                                inner = Some(((k, j), deep));
                            }
                        }
                    }
                }
            }
            j += 1;
        }
        k += 1;
    }
    match (outer, inner) {
        (Some(o), Some((i, long))) => Some((o, i, long)),
        _ => None,
    }
}

/// Writes a body as a STEP file, after checking it: that no two outlines standing at the same height touch or cross,
/// that each outline has solid on one side only all the way up, that each bore goes through one wall, and that the
/// boundary closes. `about` goes in the file's header.
pub fn step(body: &mut Body, file: &str, about: &str, when: &str) -> Result<Made, String> {
    tidy(body);
    let body = &*body;
    // No two outlines that stand at the same height may touch.
    let mut k = 0;
    while k < body.prisms.len() {
        let mut j = k + 1;
        while j < body.prisms.len() {
            let (p, o) = (&body.prisms[k], &body.prisms[j]);
            let low = if p.z0 > o.z0 { p.z0 } else { o.z0 };
            let high = less(p.z1, o.z1);
            if high - low > SAME {
                let (a, b) = (bounds(&p.segs), bounds(&o.segs));
                if !(a.2 < b.0 - 1.0 || b.2 < a.0 - 1.0 || a.3 < b.1 - 1.0 || b.3 < a.1 - 1.0) {
                    let d = apart(&p.segs, &o.segs);
                    if d < 0.01 {
                        return Err(format!("{}: {} and {} touch or cross between {} and {} mm up", body.name, p.name, o.name, fixed(low, 3), fixed(high, 3)));
                    }
                }
            }
            j += 1;
        }
        k += 1;
    }
    let zs = levels(body);
    let mut out = Out { lines: Vec::new(), keys: vec![Vec::new(); 4096] };
    let mut faces: Vec<Face> = Vec::new();
    // Which side of each outline is solid: the inside, or the outside. It must stay the same all the way up.
    let mut filled: Vec<bool> = Vec::new();
    for pr in &body.prisms {
        let (left, _) = sides(&pr.segs[0]);
        let mut first: Option<bool> = None;
        let mut k = 0;
        while k + 1 < zs.len() {
            let zm = (zs[k] + zs[k + 1]) / 2.0;
            if pr.z0 < zm && zm < pr.z1 {
                let here = solid(body, left, zs[k], true);
                match first {
                    None => first = Some(here),
                    Some(f) => {
                        if f != here {
                            return Err(format!("{}: the solid changes side of {} at {} mm up", body.name, pr.name, fixed(zs[k], 3)));
                        }
                    }
                }
            }
            k += 1;
        }
        filled.push(first.unwrap_or(true));
    }
    // The bores: the outside and inside faces of each one's wall.
    let mut pierced: Vec<(usize, usize, usize, bool)> = Vec::new();
    let mut k = 0;
    while k < body.bores.len() {
        let b = &body.bores[k];
        match walls_of(body, b) {
            Some((o, i, _)) => {
                pierced.push((o.0, o.1, k, true));
                pierced.push((i.0, i.1, k, false));
            }
            None => return Err(format!("{}: the bore {} does not go through a flat wall", body.name, b.name)),
        }
        k += 1;
    }
    // The upright faces: one for each piece of each outline, from its foot to its top.
    let mut k = 0;
    while k < body.prisms.len() {
        let pr = &body.prisms[k];
        let fill = filled[k];
        let mut j = 0;
        while j < pr.segs.len() {
            let s = pr.segs[j];
            // Round the face as seen from the side it faces, with the solid behind it.
            let edges = if fill {
                vec![flat(&mut out, &s, pr.z0, true), upright(&mut out, s.b, pr.z0, pr.z1, true), flat(&mut out, &s, pr.z1, false), upright(&mut out, s.a, pr.z0, pr.z1, false)]
            } else {
                vec![flat(&mut out, &s, pr.z0, false), upright(&mut out, s.a, pr.z0, pr.z1, true), flat(&mut out, &s, pr.z1, true), upright(&mut out, s.b, pr.z0, pr.z1, false)]
            };
            let surface = if s.arc {
                let pl = out.place((s.c.0, s.c.1, pr.z0), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0));
                out.add(format!("CYLINDRICAL_SURFACE('',#{},{})", pl, fixed(s.r, 6)))
            } else {
                let (_, d) = middle(&s);
                let n = if fill { (d.1, -d.0) } else { (-d.1, d.0) };
                let pl = out.place((s.a.0, s.a.1, pr.z0), (n.0, n.1, 0.0), (d.0, d.1, 0.0));
                out.add(format!("PLANE('',#{})", pl))
            };
            let mut loops = vec![edges];
            // A bore through this face.
            for (pk, pj, bk, outside) in &pierced {
                if *pk == k && *pj == j {
                    let b = &body.bores[*bk];
                    let (c, _, _) = bore_rings(body, b);
                    let ring = if *outside { c.0 } else { c.1 };
                    let (a1, a2) = arcs(&mut out, b, ring);
                    loops.push(if *outside { vec![(a2, false), (a1, false)] } else { vec![(a1, true), (a2, true)] });
                }
            }
            faces.push(Face { surface, same: !s.arc || fill, loops });
            j += 1;
        }
        k += 1;
    }
    // The bores' own faces: two halves of a cylinder each.
    for b in &body.bores {
        let ((c_out, c_in), up, side) = bore_rings(body, b);
        let (o1, o2) = arcs(&mut out, b, c_out);
        let (i1, i2) = arcs(&mut out, b, c_in);
        let top = |c: (f64, f64, f64)| (c.0 + b.r * up.0, c.1 + b.r * up.1, c.2 + b.r * up.2);
        let bottom = |c: (f64, f64, f64)| (c.0 - b.r * up.0, c.1 - b.r * up.1, c.2 - b.r * up.2);
        let (l0, f0) = out.straight(top(c_in), top(c_out));
        let (lp, fp) = out.straight(bottom(c_in), bottom(c_out));
        let pl = out.place(c_in, (b.out.0, b.out.1, 0.0), up);
        let surface = out.add(format!("CYLINDRICAL_SURFACE('',#{},{})", pl, fixed(b.r, 6)));
        faces.push(Face { surface, same: false, loops: vec![vec![(i1, false), (l0, f0), (o1, true), (lp, !fp)]] });
        faces.push(Face { surface, same: false, loops: vec![vec![(i2, false), (lp, fp), (o2, true), (l0, !f0)]] });
        let _ = side;
    }
    // The level faces: at each height, where the solid below and the solid above differ.
    for z in &zs {
        let z = *z;
        // The pieces of the outlines that start or stop here; a piece that two of them share is no boundary.
        let mut here: Vec<Seg> = Vec::new();
        let mut through: Vec<Seg> = Vec::new();
        for pr in &body.prisms {
            let ends = (pr.z0 - z).abs() < SAME || (pr.z1 - z).abs() < SAME;
            if ends {
                for s in &pr.segs {
                    here.push(*s);
                }
            } else if pr.z0 < z && z < pr.z1 {
                for s in &pr.segs {
                    through.push(*s);
                }
            }
        }
        let mut kept: Vec<Seg> = Vec::new();
        let mut gone = vec![false; here.len()];
        let mut i = 0;
        while i < here.len() {
            if !gone[i] {
                let mut j = i + 1;
                let mut twin = false;
                while j < here.len() {
                    if !gone[j] && same_piece(&here[i], &here[j]) {
                        gone[j] = true;
                        twin = true;
                        through.push(here[i]);
                        break;
                    }
                    j += 1;
                }
                if !twin {
                    kept.push(here[i]);
                }
            }
            i += 1;
        }
        if kept.is_empty() {
            continue;
        }
        let changes = |q: (f64, f64)| solid(body, q, z, false) != solid(body, q, z, true);
        // Turn each piece so that the face lies on its left.
        let mut turned: Vec<(Seg, bool)> = Vec::new();
        for s in &kept {
            let (l, r) = sides(s);
            if changes(l) {
                turned.push((*s, true));
            } else if changes(r) {
                turned.push((*s, false));
            } else {
                return Err(format!("{}: at {} mm up, an edge of an outline has the same solid on both sides", body.name, fixed(z, 3)));
            }
        }
        // A face must not run into an upright face that goes on through this height.
        for s in &through {
            let (l, r) = sides(s);
            if changes(l) || changes(r) {
                let (m, _) = middle(s);
                return Err(format!("{}: at {} mm up, a level face meets a wall that goes on through it, at ({}, {})", body.name, fixed(z, 3), fixed(m.0, 3), fixed(m.1, 3)));
            }
        }
        // Join the pieces into loops, each with the face on its left.
        let start = |t: &(Seg, bool)| if t.1 { t.0.a } else { t.0.b };
        let end = |t: &(Seg, bool)| if t.1 { t.0.b } else { t.0.a };
        let mut used = vec![false; turned.len()];
        let mut rings: Vec<Vec<(Seg, bool)>> = Vec::new();
        let mut i = 0;
        while i < turned.len() {
            if used[i] {
                i += 1;
                continue;
            }
            let mut ring = Vec::new();
            let mut e = i;
            loop {
                used[e] = true;
                ring.push(turned[e]);
                let to = end(&turned[e]);
                let mut next: Vec<usize> = Vec::new();
                let mut j = 0;
                while j < turned.len() {
                    let s = start(&turned[j]);
                    if (s.0 - to.0).abs() < SAME && (s.1 - to.1).abs() < SAME && !(used[j] && j != i) {
                        next.push(j);
                    }
                    j += 1;
                }
                if next.len() != 1 {
                    return Err(format!("{}: at {} mm up, the edges of a level face meet {} ways at ({}, {})", body.name, fixed(z, 3), next.len(), fixed(to.0, 3), fixed(to.1, 3)));
                }
                if next[0] == i {
                    break;
                }
                e = next[0];
            }
            rings.push(ring);
            i += 1;
        }
        // Outer loops go anticlockwise round their face, holes clockwise; each hole belongs to the least outer loop
        // round it.
        // Which way a loop goes makes no odds to whether a point is inside it.
        let as_segs = |ring: &Vec<(Seg, bool)>| -> Vec<Seg> {
            let mut v = Vec::new();
            for t in ring {
                v.push(t.0);
            }
            v
        };
        let mut outers: Vec<usize> = Vec::new();
        let mut holes: Vec<usize> = Vec::new();
        let mut i = 0;
        while i < rings.len() {
            if ring_area(&rings[i]) > 0.0 {
                outers.push(i);
            } else {
                holes.push(i);
            }
            i += 1;
        }
        let mut owner: Vec<Option<usize>> = vec![None; rings.len()];
        for h in &holes {
            let (m, _) = middle(&rings[*h][0].0);
            let mut best: Option<(usize, f64)> = None;
            for o in &outers {
                let segs = as_segs(&rings[*o]);
                if inside(&segs, m) {
                    let a = ring_area(&rings[*o]);
                    let better = match best {
                        Some((_, b)) => a < b,
                        None => true,
                    };
                    if better {
                        best = Some((*o, a));
                    }
                }
            }
            match best {
                Some((o, _)) => owner[*h] = Some(o),
                None => return Err(format!("{}: at {} mm up, a hole in a level face lies in no face", body.name, fixed(z, 3))),
            }
        }
        for o in &outers {
            let (l, _) = sides(&rings[*o][0].0);
            let l = if rings[*o][0].1 { l } else { sides(&rings[*o][0].0).1 };
            let up = solid(body, l, z, false);
            let mut members = vec![*o];
            for h in &holes {
                if owner[*h] == Some(*o) {
                    members.push(*h);
                }
            }
            let mut loops = Vec::new();
            for m in &members {
                let ring = &rings[*m];
                let mut uses: Vec<(usize, bool)> = Vec::new();
                for t in ring {
                    uses.push(flat(&mut out, &t.0, z, t.1));
                }
                if !up {
                    // Seen from below: the same loop, gone round the other way.
                    let mut back = Vec::new();
                    let mut n = uses.len();
                    while n > 0 {
                        n -= 1;
                        back.push((uses[n].0, !uses[n].1));
                    }
                    uses = back;
                }
                loops.push(uses);
            }
            let pl = out.place((0.0, 0.0, z), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0));
            let surface = out.add(format!("PLANE('',#{})", pl));
            faces.push(Face { surface, same: up, loops });
        }
    }
    // Every edge must be gone along once each way, by two faces.
    let mut count: Vec<(usize, usize, usize)> = Vec::new();
    for f in &faces {
        for l in &f.loops {
            for (e, along) in l {
                let b = *e;
                let mut k = 0;
                while k < count.len() && count[k].0 != b {
                    k += 1;
                }
                if k == count.len() {
                    count.push((b, 0, 0));
                }
                if *along {
                    count[k].1 += 1;
                } else {
                    count[k].2 += 1;
                }
            }
        }
    }
    for (e, f, r) in &count {
        if *f != 1 || *r != 1 {
            return Err(format!("{}: the boundary does not close: edge #{} is gone along {} times one way and {} the other: {}", body.name, e, f, r, out.lines[*e - 1]));
        }
    }
    // The faces, the shell and the solid.
    let mut ids = Vec::new();
    for f in &faces {
        let mut bounds = Vec::new();
        let mut first = true;
        for l in &f.loops {
            let mut oriented = Vec::new();
            for (e, along) in l {
                oriented.push(format!("#{}", out.add(format!("ORIENTED_EDGE('',*,*,#{},{})", e, if *along { ".T." } else { ".F." }))));
            }
            let lp = out.add(format!("EDGE_LOOP('',({}))", oriented.join(",")));
            bounds.push(format!("#{}", out.add(format!("{}('',#{},.T.)", if first { "FACE_OUTER_BOUND" } else { "FACE_BOUND" }, lp))));
            first = false;
        }
        ids.push(format!("#{}", out.add(format!("ADVANCED_FACE('',({}),#{},{})", bounds.join(","), f.surface, if f.same { ".T." } else { ".F." }))));
    }
    let shell = out.add(format!("CLOSED_SHELL('',({}))", ids.join(",")));
    let solid_id = out.add(format!("MANIFOLD_SOLID_BREP('{}',#{})", body.name, shell));
    Ok(Made { text: document(&out, solid_id, &body.name, file, about, when), volume: volume(body), faces: faces.len() })
}

fn ring_area(ring: &Vec<(Seg, bool)>) -> f64 {
    let mut a = 0.0;
    for (s, along) in ring {
        let sign = if *along { 1.0 } else { -1.0 };
        a += sign * (s.a.0 * s.b.1 - s.b.0 * s.a.1) / 2.0;
        if s.arc {
            let t = sweep(s);
            a += sign * s.r * s.r / 2.0 * (t - t.sin());
        }
    }
    a
}

fn same_piece(p: &Seg, o: &Seg) -> bool {
    let near = |u: (f64, f64), v: (f64, f64)| (u.0 - v.0).abs() < SAME && (u.1 - v.1).abs() < SAME;
    if p.arc != o.arc {
        return false;
    }
    if p.arc {
        return near(p.c, o.c) && (p.r - o.r).abs() < SAME && near(p.a, o.a) && near(p.b, o.b);
    }
    (near(p.a, o.a) && near(p.b, o.b)) || (near(p.a, o.b) && near(p.b, o.a))
}

/// A bore's circle on its wall's outside face and on its inside face, which way is up across the bore, and which way
/// along the wall.
fn bore_rings(body: &Body, b: &Bore) -> (((f64, f64, f64), (f64, f64, f64)), (f64, f64, f64), (f64, f64, f64)) {
    let long = match walls_of(body, b) {
        Some((_, _, l)) => l,
        None => 0.0,
    };
    let c_out = b.at;
    let c_in = (b.at.0 - b.out.0 * long, b.at.1 - b.out.1 * long, b.at.2);
    ((c_out, c_in), (0.0, 0.0, 1.0), (b.out.1, -b.out.0, 0.0))
}

/// A bore's circle at `c`, as two arcs that turn about the bore's way out: over the top from the top to the bottom, and
/// back round.
fn arcs(out: &mut Out, b: &Bore, c: (f64, f64, f64)) -> (usize, usize) {
    let axis = (b.out.0, b.out.1, 0.0);
    let up = (0.0, 0.0, 1.0);
    let top = (c.0, c.1, c.2 + b.r);
    let bottom = (c.0, c.1, c.2 - b.r);
    let a1 = out.round(c, axis, up, b.r, top, bottom);
    let a2 = out.round(c, axis, up, b.r, bottom, top);
    (a1, a2)
}

fn document(out: &Out, solid: usize, name: &str, file: &str, about: &str, when: &str) -> String {
    let mut text = String::from("ISO-10303-21;\nHEADER;\n");
    text.push_str(&format!("FILE_DESCRIPTION(('{}'),'2;1');\n", about.replace("'", "")));
    text.push_str(&format!("FILE_NAME('{}','{}',('Kirchhoff product designer'),(''),'Kirchhoff','Kirchhoff product designer','');\n", file, when));
    text.push_str("FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n");
    let mut k = 0;
    while k < out.lines.len() {
        text.push_str(&format!("#{}={};\n", k + 1, out.lines[k]));
        k += 1;
    }
    // The product, its shape, and the units: millimetres and radians.
    let n = out.lines.len();
    let id = |j: usize| n + j;
    let rows = vec![
        String::from("APPLICATION_CONTEXT('core data for automotive mechanical design processes')"),
        format!("APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{})", id(1)),
        format!("PRODUCT_CONTEXT('',#{},'mechanical')", id(1)),
        format!("PRODUCT('{}','{}','',(#{}))", name, name, id(3)),
        format!("PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#{}))", id(4)),
        format!("PRODUCT_DEFINITION_FORMATION('','',#{})", id(4)),
        format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{},'design')", id(1)),
        format!("PRODUCT_DEFINITION('design','',#{},#{})", id(6), id(7)),
        format!("PRODUCT_DEFINITION_SHAPE('','',#{})", id(8)),
        format!("SHAPE_DEFINITION_REPRESENTATION(#{},#{})", id(9), id(11)),
        format!("ADVANCED_BREP_SHAPE_REPRESENTATION('{}',(#{},#{}),#{})", name, solid, id(12), id(16)),
        format!("AXIS2_PLACEMENT_3D('',#{},#{},#{})", id(13), id(14), id(15)),
        String::from("CARTESIAN_POINT('',(0.,0.,0.))"),
        String::from("DIRECTION('',(0.,0.,1.))"),
        String::from("DIRECTION('',(1.,0.,0.))"),
        format!("( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{})) GLOBAL_UNIT_ASSIGNED_CONTEXT((#{},#{},#{})) REPRESENTATION_CONTEXT('','3D') )", id(17), id(18), id(19), id(20)),
        format!("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-05),#{},'distance_accuracy_value','')", id(18)),
        String::from("( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) )"),
        String::from("( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) )"),
        String::from("( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() )"),
    ];
    let mut j = 0;
    while j < rows.len() {
        text.push_str(&format!("#{}={};\n", n + j + 1, rows[j]));
        j += 1;
    }
    text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    text
}
