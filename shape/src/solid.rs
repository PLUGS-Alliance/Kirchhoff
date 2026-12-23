//! Solids as a person sees them: with rounded edges, tapered sides, bent leads and wound wire. Each is drawn in a frame
//! of its own, `u` and `w` across and `h` up, and lands in the triangles of one finish.

use crate::geom::{add, cross, dot, long, p, scale, sub, unit, P};
use crate::mesh::Prim;

const FULL: f64 = 2.0 * std::f64::consts::PI;

/// Where a solid stands and how it is turned: its foot, and its three axes, each one unit long.
#[derive(Clone, Copy)]
pub struct Frame {
    pub o: P,
    pub u: P,
    pub h: P,
    pub w: P,
}

impl Frame {
    /// Standing up at a place: `u` along x, `w` along z.
    pub fn up(o: P) -> Frame {
        Frame { o, u: p(1.0, 0.0, 0.0), h: p(0.0, 1.0, 0.0), w: p(0.0, 0.0, 1.0) }
    }

    /// Lying with its height along an axis: "x", "y" (the land's y, which is z here) or anything else for up.
    pub fn along(o: P, axis: &str) -> Frame {
        match axis {
            "x" => Frame { o, u: p(0.0, 0.0, 1.0), h: p(1.0, 0.0, 0.0), w: p(0.0, 1.0, 0.0) },
            "y" => Frame { o, u: p(1.0, 0.0, 0.0), h: p(0.0, 0.0, 1.0), w: p(0.0, 1.0, 0.0) },
            _ => Frame::up(o),
        }
    }

    pub fn at(&self, u: f64, h: f64, w: f64) -> P {
        add(self.o, self.way(u, h, w))
    }

    pub fn way(&self, u: f64, h: f64, w: f64) -> P {
        add(scale(self.u, u), add(scale(self.h, h), scale(self.w, w)))
    }
}

/// One height of a loft: half its size along `u` and along `w`, the radius of its corners, and where its middle lies.
#[derive(Clone, Copy)]
pub struct Level {
    pub h: f64,
    pub a: f64,
    pub b: f64,
    pub r: f64,
    pub cu: f64,
    pub cw: f64,
}

pub fn level(h: f64, a: f64, b: f64, r: f64) -> Level {
    Level { h, a, b, r, cu: 0.0, cw: 0.0 }
}

/// The solids of one part or one picture, each finish's triangles together.
pub struct Work {
    pub names: Vec<String>,
    pub prims: Vec<Prim>,
}

impl Work {
    pub fn new() -> Work {
        Work { names: Vec::new(), prims: Vec::new() }
    }

    /// The triangles of a finish, by its name.
    pub fn on(&mut self, finish: &str) -> &mut Prim {
        let mut k = 0;
        while k < self.names.len() && self.names[k].as_str() != finish {
            k += 1;
        }
        if k == self.names.len() {
            self.names.push(String::from(finish));
            self.prims.push(Prim::new(k));
        }
        &mut self.prims[k]
    }

    pub fn triangles(&self) -> usize {
        let mut n = 0;
        for prim in &self.prims {
            n += prim.idx.len() / 3;
        }
        n
    }

    /// The least box round everything, or None if there is nothing.
    pub fn bounds(&self) -> Option<(P, P)> {
        let (mut lo, mut hi) = (p(f64::MAX, f64::MAX, f64::MAX), p(-f64::MAX, -f64::MAX, -f64::MAX));
        let mut any = false;
        for prim in &self.prims {
            let mut k = 0;
            while k + 2 < prim.pos.len() {
                let (x, y, z) = (prim.pos[k], prim.pos[k + 1], prim.pos[k + 2]);
                lo = p(less(lo.x, x), less(lo.y, y), less(lo.z, z));
                hi = p(more(hi.x, x), more(hi.y, y), more(hi.z, z));
                any = true;
                k += 3;
            }
        }
        if any { Some((lo, hi)) } else { None }
    }
}

pub fn less(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

pub fn more(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

/// A solid whose outline seen from above is a rectangle with round corners, or a circle where `a`, `b` and `r` are the
/// same, of a size that changes with its height. `per` pieces go round each corner. Two bands that meet at a shallow
/// angle share a rounded edge; at a steep one the edge is sharp. `ends` closes the first level and the last.
pub fn loft(prim: &mut Prim, f: &Frame, levels: &Vec<Level>, per: usize, ends: bool) {
    let n = 4 * (per + 1);
    let mut turns = Vec::new();
    let mut c = 0;
    while c < 4 {
        let mut k = 0;
        while k <= per {
            let t = std::f64::consts::PI * 0.5 * (c as f64 + k as f64 / per as f64);
            let (su, sw) = match c {
                0 => (1.0, 1.0),
                1 => (-1.0, 1.0),
                2 => (-1.0, -1.0),
                _ => (1.0, -1.0),
            };
            turns.push((t.cos(), t.sin(), su, sw));
            k += 1;
        }
        c += 1;
    }
    let point = |l: &Level, k: usize| -> P {
        let (c, s, su, sw) = turns[k];
        f.at(l.cu + su * (l.a - l.r) + l.r * c, l.h, l.cw + sw * (l.b - l.r) + l.r * s)
    };
    // Each band's normal at each corner of the outline.
    let mut slopes: Vec<Vec<P>> = Vec::new();
    let mut i = 0;
    while i + 1 < levels.len() {
        let (lo, hi) = (&levels[i], &levels[i + 1]);
        let dh = hi.h - lo.h;
        let mut row = Vec::new();
        let mut k = 0;
        while k < n {
            let (c, s, _, _) = turns[k];
            let out = ((hi.a - hi.r) - (lo.a - lo.r)) * c.abs() + ((hi.b - hi.r) - (lo.b - lo.r)) * s.abs() + (hi.r - lo.r) + (hi.cu - lo.cu) * c + (hi.cw - lo.cw) * s;
            let long = (dh * dh + out * out).sqrt();
            let (up, side) = if long > 1.0e-9 { (-out / long, dh / long) } else { (0.0, 1.0) };
            row.push(f.way(c * side, up, s * side));
            k += 1;
        }
        slopes.push(row);
        i += 1;
    }
    let blend = 0.80;
    let mut i = 0;
    while i + 1 < levels.len() {
        let (mut low, mut high) = (Vec::new(), Vec::new());
        let mut k = 0;
        while k < n {
            let here = slopes[i][k];
            let below = if i > 0 && dot(slopes[i - 1][k], here) > blend { unit(add(slopes[i - 1][k], here)) } else { here };
            let above = if i + 1 < slopes.len() && dot(slopes[i + 1][k], here) > blend { unit(add(slopes[i + 1][k], here)) } else { here };
            low.push(prim.vertex(point(&levels[i], k), below));
            high.push(prim.vertex(point(&levels[i + 1], k), above));
            k += 1;
        }
        let mut k = 0;
        while k < n {
            let m = (k + 1) % n;
            let out = unit(add(slopes[i][k], slopes[i][m]));
            facet(prim, low[k], low[m], high[m], out);
            facet(prim, low[k], high[m], high[k], out);
            k += 1;
        }
        i += 1;
    }
    if ends && levels.len() > 0 {
        for (l, n_up) in [(&levels[0], -1.0), (&levels[levels.len() - 1], 1.0)] {
            if l.a < 1.0e-6 || l.b < 1.0e-6 {
                continue;
            }
            let up = scale(f.h, n_up);
            let middle = prim.vertex(f.at(l.cu, l.h, l.cw), up);
            let mut ring = Vec::new();
            let mut k = 0;
            while k < n {
                ring.push(prim.vertex(point(l, k), up));
                k += 1;
            }
            let mut k = 0;
            while k < n {
                facet(prim, middle, ring[k], ring[(k + 1) % n], up);
                k += 1;
            }
        }
    }
}

/// A triangle, left out if it has no area.
fn facet(prim: &mut Prim, a: u32, b: u32, c: u32, n: P) {
    let (pa, pb, pc) = (spot(prim, a), spot(prim, b), spot(prim, c));
    if long(cross(sub(pb, pa), sub(pc, pa))) > 1.0e-9 {
        prim.triangle(a, b, c, n);
    }
}

fn spot(prim: &Prim, k: u32) -> P {
    let i = k as usize * 3;
    p(prim.pos[i], prim.pos[i + 1], prim.pos[i + 2])
}

/// The levels of a block from `h0` to `h1` with its corners rounded by `r` and its top and bottom edges by `e0` and `e1`.
pub fn block(h0: f64, h1: f64, a: f64, b: f64, r: f64, e0: f64, e1: f64) -> Vec<Level> {
    let mut out = Vec::new();
    let steps = if more(e0, e1) > 0.021 { 3 } else { 1 };
    let mut k = 0;
    if e0 > 0.0 {
        while k < steps {
            let t = std::f64::consts::PI * 0.5 * k as f64 / steps as f64;
            let inset = e0 * (1.0 - t.sin());
            out.push(shrunk(h0 + e0 * (1.0 - t.cos()), a, b, r, inset));
            k += 1;
        }
    }
    out.push(level(h0 + e0, a, b, r));
    out.push(level(h1 - e1, a, b, r));
    if e1 > 0.0 {
        k = 1;
        while k <= steps {
            let t = std::f64::consts::PI * 0.5 * k as f64 / steps as f64;
            let inset = e1 * (1.0 - t.cos());
            out.push(shrunk(h1 - e1 * (1.0 - t.sin()), a, b, r, inset));
            k += 1;
        }
    }
    out
}

fn shrunk(h: f64, a: f64, b: f64, r: f64, by: f64) -> Level {
    let small = more(r - by, more(r, 0.001) * 0.25);
    let small = less(small, less(a - by, b - by));
    level(h, a - by, b - by, small)
}

/// A moulded body: widest at the height `part`, where the two halves of the mould met, and leaning in from there by
/// `lean` for each millimetre up or down. `a` and `b` are its half sizes at its widest.
pub fn moulded(h0: f64, h1: f64, part: f64, a: f64, b: f64, r: f64, lean: f64, e: f64) -> Vec<Level> {
    let mut out = Vec::new();
    let steps = if e > 0.021 { 3 } else { 1 };
    let foot = lean * (part - h0);
    let head = lean * (h1 - part);
    let mut k = 0;
    while k <= steps {
        let t = std::f64::consts::PI * 0.5 * k as f64 / steps as f64;
        out.push(shrunk(h0 + e * (1.0 - t.cos()), a - foot, b - foot, r, e * (1.0 - t.sin())));
        k += 1;
    }
    out.push(level(part, a, b, r));
    k = 0;
    while k <= steps {
        let t = std::f64::consts::PI * 0.5 * k as f64 / steps as f64;
        out.push(shrunk(h1 - e * (1.0 - t.sin()), a - head, b - head, r, e * (1.0 - t.cos())));
        k += 1;
    }
    out
}

/// How far a moulded body's top leans in on each side: at -u, +u, -w and +w.
#[derive(Clone, Copy)]
pub struct Lean {
    pub u0: f64,
    pub u1: f64,
    pub w0: f64,
    pub w1: f64,
}

/// A moulded body whose sides lean in by amounts of their own above the parting height, and by `under` below it.
pub fn leaning(h0: f64, h1: f64, part: f64, a: f64, b: f64, r: f64, under: f64, top: &Lean, e: f64) -> Vec<Level> {
    let mut out = Vec::new();
    let steps = 3;
    let mut k = 0;
    while k <= steps {
        let t = std::f64::consts::PI * 0.5 * k as f64 / steps as f64;
        out.push(shrunk(h0 + e * (1.0 - t.cos()), a - under, b - under, r, e * (1.0 - t.sin())));
        k += 1;
    }
    out.push(level(part, a, b, r));
    let (ta, tb) = (a - (top.u0 + top.u1) / 2.0, b - (top.w0 + top.w1) / 2.0);
    let share = (h1 - e - part) / more(h1 - part, 0.001);
    k = 0;
    while k <= steps {
        let t = std::f64::consts::PI * 0.5 * k as f64 / steps as f64;
        let mut one = shrunk(h1 - e * (1.0 - t.sin()), ta, tb, r, e * (1.0 - t.cos()));
        if k == 0 {
            one = level(h1 - e, a - (a - ta) * share, b - (b - tb) * share, r);
        }
        one.cu = (top.u0 - top.u1) / 2.0;
        one.cw = (top.w0 - top.w1) / 2.0;
        if k == 0 {
            one.cu = one.cu * share;
            one.cw = one.cw * share;
        }
        out.push(one);
        k += 1;
    }
    out
}

/// A box between two corners, in the part's own frame, with its edges rounded by `e`.
pub fn brick(prim: &mut Prim, lo: P, hi: P, e: f64) {
    let (a, b, t) = ((hi.x - lo.x) / 2.0, (hi.z - lo.z) / 2.0, hi.y - lo.y);
    let e = less(e, less(less(a, b), t / 2.0) * 0.95);
    let f = Frame::up(p((lo.x + hi.x) / 2.0, lo.y, (lo.z + hi.z) / 2.0));
    loft(prim, &f, &block(0.0, t, a, b, more(e, 0.001), e, e), if e > 0.02 { 3 } else { 1 }, true);
}

/// Turned on a lathe: the outline as (radius, height) going up the outside, about the frame's `h`.
pub fn turned(prim: &mut Prim, f: &Frame, outline: &Vec<(f64, f64)>, per: usize, ends: bool) {
    let mut levels = Vec::new();
    for (r, h) in outline {
        levels.push(level(*h, *r, *r, *r));
    }
    loft(prim, f, &levels, per, ends);
}

/// A round bar with its end edges rounded.
pub fn bar(prim: &mut Prim, f: &Frame, h0: f64, h1: f64, r: f64, e: f64, per: usize) {
    loft(prim, f, &block(h0, h1, r, r, r, e, e), per, true);
}

/// A ring: from the radius `r0` to `r1` and from `h0` to `h1`, its four edges rounded.
pub fn hoop(prim: &mut Prim, f: &Frame, r0: f64, r1: f64, h0: f64, h1: f64, e: f64, per: usize) {
    let steps = 3;
    let mut line: Vec<(f64, f64)> = Vec::new();
    // Up the outside, over the top, down the inside and back under.
    let corners = [(r1 - e, h0 + e, -0.5), (r1 - e, h1 - e, 0.0), (r0 + e, h1 - e, 0.5), (r0 + e, h0 + e, 1.0)];
    for (cr, ch, from) in corners {
        let mut k = 0;
        while k <= steps {
            let t = std::f64::consts::PI * (from + 0.5 * k as f64 / steps as f64);
            line.push((cr + e * t.cos(), ch + e * t.sin()));
            k += 1;
        }
    }
    let first = line[0];
    line.push(first);
    turned(prim, f, &line, per, false);
}

/// A polyline with each inner corner rounded by `r`, in `steps` pieces.
pub fn eased(path: &Vec<P>, r: f64, steps: usize) -> Vec<P> {
    if path.len() < 3 {
        return path.clone();
    }
    let mut out = vec![path[0]];
    let mut k = 1;
    while k + 1 < path.len() {
        let (back, on) = (sub(path[k - 1], path[k]), sub(path[k + 1], path[k]));
        let cut = less(r, less(long(back), long(on)) * 0.48);
        let (a, b) = (add(path[k], scale(unit(back), cut)), add(path[k], scale(unit(on), cut)));
        let mut j = 0;
        while j <= steps {
            let t = j as f64 / steps as f64;
            // A curve with the corner as its control point: close to an arc for a right angle.
            let q = add(add(scale(a, (1.0 - t) * (1.0 - t)), scale(path[k], 2.0 * t * (1.0 - t))), scale(b, t * t));
            out.push(q);
            j += 1;
        }
        k += 1;
    }
    out.push(path[path.len() - 1]);
    out
}

/// Round wire along a path, closed at its ends.
pub fn wire(prim: &mut Prim, path: &Vec<P>, r: f64, sides: usize) {
    if path.len() < 2 {
        return;
    }
    let mut side = {
        let along = unit(sub(path[1], path[0]));
        let other = if along.y.abs() < 0.9 { p(0.0, 1.0, 0.0) } else { p(1.0, 0.0, 0.0) };
        unit(cross(along, other))
    };
    let mut last: Vec<u32> = Vec::new();
    let mut last_out: Vec<P> = Vec::new();
    let mut i = 0;
    while i < path.len() {
        let before = if i > 0 { unit(sub(path[i], path[i - 1])) } else { unit(sub(path[1], path[0])) };
        let after = if i + 1 < path.len() { unit(sub(path[i + 1], path[i])) } else { before };
        let along = unit(add(before, after));
        side = unit(sub(side, scale(along, dot(side, along))));
        let other = cross(along, side);
        let (mut ring, mut outs) = (Vec::new(), Vec::new());
        let mut k = 0;
        while k < sides {
            let t = FULL * k as f64 / sides as f64;
            let n = add(scale(side, t.cos()), scale(other, t.sin()));
            ring.push(prim.vertex(add(path[i], scale(n, r)), n));
            outs.push(n);
            k += 1;
        }
        if i > 0 {
            let mut k = 0;
            while k < sides {
                let m = (k + 1) % sides;
                let out = unit(add(outs[k], last_out[m]));
                facet(prim, last[k], last[m], ring[m], out);
                facet(prim, last[k], ring[m], ring[k], out);
                k += 1;
            }
        }
        if i == 0 || i + 1 == path.len() {
            let n = if i == 0 { scale(along, -1.0) } else { along };
            let middle = prim.vertex(path[i], n);
            let mut cap = Vec::new();
            for out in &outs {
                cap.push(prim.vertex(add(path[i], scale(*out, r)), n));
            }
            let mut k = 0;
            while k < sides {
                facet(prim, middle, cap[k], cap[(k + 1) % sides], n);
                k += 1;
            }
        }
        last = ring;
        last_out = outs;
        i += 1;
    }
}

/// A flat lead, bent along a path in a plane: `path` is its middle line, `across` the way its width goes, `wide` its
/// width at each point of the path and `thick` its thickness.
pub fn strap(prim: &mut Prim, path: &Vec<P>, across: P, wide: &Vec<f64>, thick: f64) {
    let n = path.len();
    if n < 2 || wide.len() != n {
        return;
    }
    let (mut ends, mut outs) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < n {
        let before = if i > 0 { unit(sub(path[i], path[i - 1])) } else { unit(sub(path[1], path[0])) };
        let after = if i + 1 < n { unit(sub(path[i + 1], path[i])) } else { before };
        let along = unit(add(before, after));
        let out = unit(cross(across, along));
        // Wider at a bend, so that the thickness stays the same along the straight parts.
        let k = more(dot(before, along), 0.5);
        let (h, t) = (scale(across, wide[i] / 2.0), scale(out, thick / 2.0 / k));
        ends.push([add(path[i], add(h, t)), add(path[i], sub(t, h)), sub(path[i], add(h, t)), add(path[i], sub(h, t))]);
        outs.push(out);
        i += 1;
    }
    let mut i = 0;
    while i + 1 < n {
        let (a, b) = (ends[i], ends[i + 1]);
        let (oa, ob) = (outs[i], outs[i + 1]);
        for (j, m, sign) in [(0, 1, 1.0), (2, 3, -1.0)] {
            let (na, nb) = (scale(oa, sign), scale(ob, sign));
            let (v0, v1) = (prim.vertex(a[j], na), prim.vertex(a[m], na));
            let (v2, v3) = (prim.vertex(b[m], nb), prim.vertex(b[j], nb));
            let out = unit(add(na, nb));
            facet(prim, v0, v1, v2, out);
            facet(prim, v0, v2, v3, out);
        }
        for (j, m, sign) in [(3, 0, 1.0), (1, 2, -1.0)] {
            let na = scale(across, sign);
            let (v0, v1) = (prim.vertex(a[j], na), prim.vertex(a[m], na));
            let (v2, v3) = (prim.vertex(b[m], na), prim.vertex(b[j], na));
            facet(prim, v0, v1, v2, na);
            facet(prim, v0, v2, v3, na);
        }
        i += 1;
    }
    let tail = unit(sub(path[0], path[1]));
    let head = unit(sub(path[n - 1], path[n - 2]));
    prim.quad(ends[0][0], ends[0][1], ends[0][2], ends[0][3], tail);
    prim.quad(ends[n - 1][0], ends[n - 1][1], ends[n - 1][2], ends[n - 1][3], head);
}

/// Wire wound round a ring core that lies about the frame's `h`: `turns` turns spread over `span` of a full turn from
/// `start`, each lying `r` off the core's faces, which reach from `r0` to `r1` and from `h0` to `h1`.
pub fn wound(prim: &mut Prim, f: &Frame, r0: f64, r1: f64, h0: f64, h1: f64, r: f64, turns: usize, start: f64, span: f64, sides: usize) -> (P, P) {
    let mut line = Vec::new();
    let (i0, i1, l0, l1) = (r0 - r, r1 + r, h0 - r, h1 + r);
    // Out over the top, down the outside, in under the bottom and up through the middle.
    let corners = [(i1, l1), (i1, l0), (i0, l0), (i0, l1)];
    let steps = turns * 4 + 1;
    let mut k = 0;
    while k < steps {
        let (cr, ch) = corners[k % 4];
        // The turn moves on along the ring while it passes over and under.
        let t = FULL * (start + span * (k as f64 / 4.0) / turns as f64);
        line.push(f.at(cr * t.cos(), ch, cr * t.sin()));
        k += 1;
    }
    let path = eased(&line, r * 2.2, 3);
    wire(prim, &path, r, sides);
    (line[0], line[line.len() - 1])
}

/// Twice the area of a triangle in the plane, above zero when it turns anticlockwise.
fn twice(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// Cuts a simple outline into triangles, ear by ear. The outline runs anticlockwise.
fn ears(outline: &Vec<(f64, f64)>) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = Vec::new();
    let mut k = 0;
    while k < outline.len() {
        left.push(k);
        k += 1;
    }
    let mut out = Vec::new();
    let mut tries = 0;
    let mut at = 0;
    while left.len() > 3 && tries < outline.len() * outline.len() + 8 {
        let n = left.len();
        let (i, j, m) = (left[(at + n - 1) % n], left[at % n], left[(at + 1) % n]);
        let (a, b, c) = (outline[i], outline[j], outline[m]);
        let mut ear = twice(a, b, c) > 1.0e-9;
        if ear {
            for q in &left {
                let d = outline[*q];
                if *q != i && *q != j && *q != m && twice(a, b, d) > -1.0e-9 && twice(b, c, d) > -1.0e-9 && twice(c, a, d) > -1.0e-9 {
                    ear = false;
                }
            }
        }
        if ear {
            out.push([i, j, m]);
            left.remove(at % n);
        } else {
            at += 1;
        }
        if at >= left.len() {
            at = 0;
        }
        tries += 1;
    }
    if left.len() == 3 {
        out.push([left[0], left[1], left[2]]);
    }
    out
}

/// A straight solid over any simple outline in the frame's `u` and `w`, from `h0` to `h1`, with a small bevel `e` round
/// both ends.
pub fn prism(prim: &mut Prim, f: &Frame, outline: &Vec<(f64, f64)>, h0: f64, h1: f64, e: f64) {
    let n = outline.len();
    if n < 3 {
        return;
    }
    let mut area = 0.0;
    let mut k = 0;
    while k < n {
        let (a, b) = (outline[k], outline[(k + 1) % n]);
        area += a.0 * b.1 - b.0 * a.1;
        k += 1;
    }
    let mut round = outline.clone();
    if area < 0.0 {
        round = Vec::new();
        let mut k = n;
        while k > 0 {
            k -= 1;
            round.push(outline[k]);
        }
    }
    // Each edge moved in by the bevel; its corners where the moved edges meet.
    let mut inner = Vec::new();
    let mut k = 0;
    while k < n {
        let (a, b, c) = (round[(k + n - 1) % n], round[k], round[(k + 1) % n]);
        let (l1, l2) = (((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1)).sqrt(), ((c.0 - b.0) * (c.0 - b.0) + (c.1 - b.1) * (c.1 - b.1)).sqrt());
        let (n1, n2) = ((-(b.1 - a.1) / more(l1, 1.0e-9), (b.0 - a.0) / more(l1, 1.0e-9)), (-(c.1 - b.1) / more(l2, 1.0e-9), (c.0 - b.0) / more(l2, 1.0e-9)));
        let along = more(1.0 + n1.0 * n2.0 + n1.1 * n2.1, 0.3);
        inner.push((b.0 + (n1.0 + n2.0) * e / along, b.1 + (n1.1 + n2.1) * e / along));
        k += 1;
    }
    let parts = ears(&inner);
    for (h, s) in [(h0, -1.0), (h1, 1.0)] {
        let up = f.way(0.0, s, 0.0);
        let mut ids = Vec::new();
        for q in &inner {
            ids.push(prim.vertex(f.at(q.0, h, q.1), up));
        }
        for t in &parts {
            facet(prim, ids[t[0]], ids[t[1]], ids[t[2]], up);
        }
        if e > 0.0 {
            let mut k = 0;
            while k < n {
                let m = (k + 1) % n;
                let (a, b) = (round[k], round[m]);
                let long = more(((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1)).sqrt(), 1.0e-9);
                let out = f.way((b.1 - a.1) / long, s, -(b.0 - a.0) / long);
                prim.quad(f.at(a.0, h - s * e, a.1), f.at(b.0, h - s * e, b.1), f.at(inner[m].0, h, inner[m].1), f.at(inner[k].0, h, inner[k].1), unit(out));
                k += 1;
            }
        }
    }
    let mut k = 0;
    while k < n {
        let (a, b) = (round[k], round[(k + 1) % n]);
        let long = more(((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1)).sqrt(), 1.0e-9);
        let out = f.way((b.1 - a.1) / long, 0.0, -(b.0 - a.0) / long);
        prim.quad(f.at(a.0, h0 + e, a.1), f.at(b.0, h0 + e, b.1), f.at(b.0, h1 - e, b.1), f.at(a.0, h1 - e, a.1), unit(out));
        k += 1;
    }
}

/// An upright plate with rounded corners and edges, and a round hole down through it at (cx, cz) of radius `hole`.
pub fn pierced(prim: &mut Prim, lo: P, hi: P, corner: f64, e: f64, cx: f64, cz: f64, hole: f64, per: usize) {
    let (a, b) = ((hi.x - lo.x) / 2.0, (hi.z - lo.z) / 2.0);
    let (mx, mz) = ((lo.x + hi.x) / 2.0, (lo.z + hi.z) / 2.0);
    let f = Frame::up(p(mx, 0.0, mz));
    loft(prim, &f, &block(lo.y, hi.y, a, b, more(corner, 0.02), e, e), per, false);
    let r = more(corner - e, 0.01);
    let outline = crate::mesh::rounded(lo.x + e, lo.z + e, hi.x - e, hi.z - e, r, per);
    prim.holed(&outline, cx, cz, hole, per * 8, lo.y, hi.y);
}
