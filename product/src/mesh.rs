//! Solids as triangles, for the picture. Each face is turned so that its triangles go anticlockwise when seen from the
//! side that its normal points to, which is what glTF asks.

use crate::geom::{add, cross, dot, p, scale, sub, unit, Cube, P};

/// Triangles of one colour.
pub struct Prim {
    pub material: usize,
    pub pos: Vec<f64>,
    pub nor: Vec<f64>,
    pub idx: Vec<u32>,
}

impl Prim {
    pub fn new(material: usize) -> Prim {
        Prim { material, pos: Vec::new(), nor: Vec::new(), idx: Vec::new() }
    }

    fn vertex(&mut self, at: P, n: P) -> u32 {
        let k = (self.pos.len() / 3) as u32;
        self.pos.push(at.x);
        self.pos.push(at.y);
        self.pos.push(at.z);
        self.nor.push(n.x);
        self.nor.push(n.y);
        self.nor.push(n.z);
        k
    }

    fn at(&self, k: u32) -> P {
        let i = k as usize * 3;
        p(self.pos[i], self.pos[i + 1], self.pos[i + 2])
    }

    /// One triangle, turned to face `n`.
    fn triangle(&mut self, a: u32, b: u32, c: u32, n: P) {
        let face = cross(sub(self.at(b), self.at(a)), sub(self.at(c), self.at(a)));
        self.idx.push(a);
        if dot(face, n) >= 0.0 {
            self.idx.push(b);
            self.idx.push(c);
        } else {
            self.idx.push(c);
            self.idx.push(b);
        }
    }

    /// A flat face with four corners in order round it.
    fn quad(&mut self, a: P, b: P, c: P, d: P, n: P) {
        let i = self.vertex(a, n);
        let j = self.vertex(b, n);
        let k = self.vertex(c, n);
        let l = self.vertex(d, n);
        self.triangle(i, j, k, n);
        self.triangle(i, k, l, n);
    }

    pub fn cube(&mut self, c: &Cube) {
        let (a, b) = (c.lo, c.hi);
        self.quad(p(a.x, a.y, a.z), p(b.x, a.y, a.z), p(b.x, a.y, b.z), p(a.x, a.y, b.z), p(0.0, -1.0, 0.0));
        self.quad(p(a.x, b.y, a.z), p(b.x, b.y, a.z), p(b.x, b.y, b.z), p(a.x, b.y, b.z), p(0.0, 1.0, 0.0));
        self.quad(p(a.x, a.y, a.z), p(a.x, b.y, a.z), p(a.x, b.y, b.z), p(a.x, a.y, b.z), p(-1.0, 0.0, 0.0));
        self.quad(p(b.x, a.y, a.z), p(b.x, b.y, a.z), p(b.x, b.y, b.z), p(b.x, a.y, b.z), p(1.0, 0.0, 0.0));
        self.quad(p(a.x, a.y, a.z), p(b.x, a.y, a.z), p(b.x, b.y, a.z), p(a.x, b.y, a.z), p(0.0, 0.0, -1.0));
        self.quad(p(a.x, a.y, b.z), p(b.x, a.y, b.z), p(b.x, b.y, b.z), p(a.x, b.y, b.z), p(0.0, 0.0, 1.0));
    }

    /// A round rod from `a` to `b`, closed at both ends.
    pub fn rod(&mut self, a: P, b: P, r: f64, sides: usize) {
        let along = unit(sub(b, a));
        let other = if along.y.abs() < 0.9 { p(0.0, 1.0, 0.0) } else { p(1.0, 0.0, 0.0) };
        let v = unit(cross(along, other));
        let w = cross(along, v);
        let mut ring = Vec::new();
        let mut k = 0;
        while k < sides {
            let turn = 2.0 * std::f64::consts::PI * k as f64 / sides as f64;
            ring.push(add(scale(v, turn.cos()), scale(w, turn.sin())));
            k += 1;
        }
        let mut k = 0;
        while k < sides {
            let (n0, n1) = (ring[k], ring[(k + 1) % sides]);
            let i = self.vertex(add(a, scale(n0, r)), n0);
            let j = self.vertex(add(a, scale(n1, r)), n1);
            let m = self.vertex(add(b, scale(n1, r)), n1);
            let l = self.vertex(add(b, scale(n0, r)), n0);
            let out = unit(add(n0, n1));
            self.triangle(i, j, m, out);
            self.triangle(i, m, l, out);
            k += 1;
        }
        for (end, n) in [(a, scale(along, -1.0)), (b, along)] {
            let middle = self.vertex(end, n);
            let mut k = 0;
            while k < sides {
                let i = self.vertex(add(end, scale(ring[k], r)), n);
                let j = self.vertex(add(end, scale(ring[(k + 1) % sides], r)), n);
                self.triangle(middle, i, j, n);
                k += 1;
            }
        }
    }

    /// A flat solid from `y0` up to `y1` over an outline seen from above, given as (x, z) going round it. The outline
    /// has to be convex.
    pub fn slab(&mut self, outline: &Vec<(f64, f64)>, y0: f64, y1: f64) {
        for (y, n) in [(y0, p(0.0, -1.0, 0.0)), (y1, p(0.0, 1.0, 0.0))] {
            let first = self.vertex(p(outline[0].0, y, outline[0].1), n);
            let mut k = 1;
            while k + 1 < outline.len() {
                let i = self.vertex(p(outline[k].0, y, outline[k].1), n);
                let j = self.vertex(p(outline[k + 1].0, y, outline[k + 1].1), n);
                self.triangle(first, i, j, n);
                k += 1;
            }
        }
        self.sides(outline, y0, y1, true);
    }

    /// The upright faces round an outline, facing out of it or into it.
    fn sides(&mut self, outline: &Vec<(f64, f64)>, y0: f64, y1: f64, out: bool) {
        let middle = centre(outline);
        let mut k = 0;
        while k < outline.len() {
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            let mid = ((a.0 + b.0) / 2.0 - middle.0, (a.1 + b.1) / 2.0 - middle.1);
            // The face's normal, across the edge and away from the middle.
            let mut n = unit(p(b.1 - a.1, 0.0, a.0 - b.0));
            if n.x * mid.0 + n.z * mid.1 < 0.0 {
                n = scale(n, -1.0);
            }
            if !out {
                n = scale(n, -1.0);
            }
            self.quad(p(a.0, y0, a.1), p(b.0, y0, b.1), p(b.0, y1, b.1), p(a.0, y1, a.1), n);
            k += 1;
        }
    }

    /// A wall all round: the room between an outer and an inner outline with as many points as each other, from `y0`
    /// up to `y1`.
    pub fn ring(&mut self, outer: &Vec<(f64, f64)>, inner: &Vec<(f64, f64)>, y0: f64, y1: f64) {
        for (y, n) in [(y0, p(0.0, -1.0, 0.0)), (y1, p(0.0, 1.0, 0.0))] {
            let mut k = 0;
            while k < outer.len() {
                let m = (k + 1) % outer.len();
                self.quad(p(outer[k].0, y, outer[k].1), p(outer[m].0, y, outer[m].1), p(inner[m].0, y, inner[m].1), p(inner[k].0, y, inner[k].1), n);
                k += 1;
            }
        }
        self.sides(outer, y0, y1, true);
        self.sides(inner, y0, y1, false);
    }
}

fn centre(outline: &Vec<(f64, f64)>) -> (f64, f64) {
    let (mut x, mut z) = (0.0, 0.0);
    for one in outline {
        x += one.0;
        z += one.1;
    }
    (x / outline.len() as f64, z / outline.len() as f64)
}

/// A rectangle seen from above with its corners rounded, as points going round it: `per` points to each corner.
pub fn rounded(x0: f64, z0: f64, x1: f64, z1: f64, r: f64, per: usize) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let corners = [(x1 - r, z1 - r, 0.0), (x0 + r, z1 - r, 0.5), (x0 + r, z0 + r, 1.0), (x1 - r, z0 + r, 1.5)];
    for (cx, cz, start) in corners {
        let mut k = 0;
        while k <= per {
            let turn = std::f64::consts::PI * (start + 0.5 * k as f64 / per as f64);
            out.push((cx + r * turn.cos(), cz + r * turn.sin()));
            k += 1;
        }
    }
    out
}
